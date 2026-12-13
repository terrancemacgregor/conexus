use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::error::{ConexusError, Result};
use crate::models::{
    holds_terms, KnowledgeBasedSystem, LifecycleStatus, NewTerm, Term, TermPatch, TestData,
    LIFECYCLE_DEPRECATION, LIFECYCLE_DEPRECATION_ID, LIFECYCLE_DRAFT, LIFECYCLE_DRAFT_ID,
    LIFECYCLE_PUBLISHED, LIFECYCLE_PUBLISHED_ID, LIMIT_ALT_LABEL, LIMIT_ALT_LABELS,
    LIMIT_DEFINITION, LIMIT_DESCRIPTION, LIMIT_LANGUAGE, LIMIT_LONG_DESCRIPTION, LIMIT_NAME,
    LIMIT_NOTATION, LIMIT_WORD, OBJECT_KNOWLEDGE_BASED_SYSTEM, OBJECT_TERM,
    TYPE_SKOS, TYPE_GLOSSARY, TYPE_TAXONOMY, TYPE_THESAURUS,
};
use crate::vocabulary::{check_concept_id, concept_id_from_word, same_label};

const MIGRATION_001: &str = r#"
CREATE TABLE lifecycle_status (
    id TEXT PRIMARY KEY,
    lifecycle_status_name TEXT NOT NULL UNIQUE
);

CREATE TABLE knowledge_based_system (
    id TEXT PRIMARY KEY,
    knowledge_based_system_name TEXT NOT NULL,
    type TEXT NOT NULL,
    supported_language TEXT NOT NULL,
    lifecycle_status_id TEXT NOT NULL REFERENCES lifecycle_status(id)
);

CREATE TABLE term (
    id TEXT PRIMARY KEY,
    system_id TEXT NOT NULL REFERENCES knowledge_based_system(id) ON DELETE CASCADE,
    word TEXT NOT NULL,
    definition TEXT NOT NULL,
    lifecycle_status_id TEXT NOT NULL REFERENCES lifecycle_status(id),
    UNIQUE (system_id, word)
);

CREATE TABLE version (
    id TEXT PRIMARY KEY,
    object_id TEXT NOT NULL,
    object_type TEXT NOT NULL,
    version_number INTEGER NOT NULL,
    changed_at TEXT NOT NULL,
    state_json TEXT NOT NULL,
    user_id TEXT,
    UNIQUE (object_id, version_number)
);
"#;

/// A field somebody must fill in: not blank, and no longer than the limit.
pub(crate) fn needed(field: &'static str, value: &str, limit: usize) -> Result<()> {
    if value.trim().is_empty() {
        return Err(ConexusError::Blank(field));
    }
    optional(field, value, limit)
}

/// A field somebody may leave out, but not overrun. Length is counted in
/// characters, so a reader and the server agree on what "too long" means.
pub(crate) fn optional(field: &'static str, value: &str, limit: usize) -> Result<()> {
    if value.chars().count() > limit {
        return Err(ConexusError::TooLong(field, limit));
    }
    Ok(())
}

/// The columns a knowledge system is read from, in the order
/// `system_from_row` expects.
const SYSTEM_COLUMNS: &str = "id, knowledge_based_system_name, description, long_description, \
     type, supported_language, lifecycle_status_id, namespace, prefix, archived";

fn system_from_row(row: &rusqlite::Row) -> rusqlite::Result<KnowledgeBasedSystem> {
    Ok(KnowledgeBasedSystem {
        id: row.get(0)?,
        knowledge_based_system_name: row.get(1)?,
        description: row.get(2)?,
        long_description: row.get(3)?,
        system_type: row.get(4)?,
        supported_language: row.get(5)?,
        lifecycle_status_id: row.get(6)?,
        namespace: row.get(7)?,
        prefix: row.get(8)?,
        archived: row.get(9)?,
    })
}

/// The columns a term is read from, in the order `term_from_row` expects.
const TERM_COLUMNS: &str =
    "id, system_id, word, definition, lifecycle_status_id, concept_id, notation, alt_labels, \
     parent_id";

/// The other names of a term sit in one column as a JSON list. They belong to
/// the term the way the definition does: a version of the term holds them, so
/// a restore brings them back too.
fn term_from_row(row: &rusqlite::Row) -> rusqlite::Result<Term> {
    let alt_labels: String = row.get(7)?;
    let alt_labels = serde_json::from_str(&alt_labels).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(7, rusqlite::types::Type::Text, Box::new(err))
    })?;
    Ok(Term {
        id: row.get(0)?,
        system_id: row.get(1)?,
        word: row.get(2)?,
        definition: row.get(3)?,
        lifecycle_status_id: row.get(4)?,
        concept_id: row.get(5)?,
        notation: row.get(6)?,
        alt_labels,
        parent_id: row.get(8)?,
    })
}

/// A value a caller sent that may be blank. Blank means "none".
fn filled(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// The notation a term starts with: the prefix of its list, a dot, and its
/// concept id.
pub(crate) fn default_notation(system: &KnowledgeBasedSystem, concept_id: &str) -> String {
    format!("{}.{}", system.prefix.as_deref().unwrap_or_default(), concept_id)
}

/// Tidy the other names a caller sent: no blank ones, none too long, not too
/// many, and the same name twice is kept once.
fn clean_alt_labels(labels: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for label in labels {
        needed("another name", label, LIMIT_ALT_LABEL)?;
        let label = label.trim();
        if !out.iter().any(|kept| same_label(kept, label)) {
            out.push(label.to_string());
        }
    }
    if out.len() > LIMIT_ALT_LABELS {
        return Err(ConexusError::TooMany("other names", LIMIT_ALT_LABELS));
    }
    Ok(out)
}

pub fn default_db_path() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("conexus.sqlite")
}

pub struct Conexus {
    pub(crate) conn: Connection,
}

impl Conexus {
    pub fn open_default() -> Result<Self> {
        Self::open_path(default_db_path())
    }

    pub fn open_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)?;
        conn.execute("PRAGMA foreign_keys = ON", [])?;
        let conexus = Self { conn };
        conexus.migrate()?;
        Ok(conexus)
    }

    fn migrate(&self) -> Result<()> {
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY)",
            [],
        )?;
        let mut current: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )?;
        if current < 1 {
            self.conn.execute_batch(MIGRATION_001)?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (1)", [])?;
            current = 1;
        }
        if current < 2 {
            self.migrate_to_generic_version_table()?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (2)", [])?;
            current = 2;
        }
        if current < 3 {
            // Say what a set of words is for. Older rows start with no answer.
            self.conn.execute(
                "ALTER TABLE knowledge_based_system
                 ADD COLUMN description TEXT NOT NULL DEFAULT ''",
                [],
            )?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (3)", [])?;
            current = 3;
        }
        if current < 4 {
            // Room for the whole story, not only the one line.
            self.conn.execute(
                "ALTER TABLE knowledge_based_system
                 ADD COLUMN long_description TEXT NOT NULL DEFAULT ''",
                [],
            )?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (4)", [])?;
            current = 4;
        }
        if current < 5 {
            // Machine settings: which model to call for a tool, and the key for
            // it. Deliberately outside the version table. A setting is how this
            // machine is set up, not a piece of agreed knowledge, and an API key
            // must never end up in a history a report can read back.
            self.conn.execute(
                "CREATE TABLE setting (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                )",
                [],
            )?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (5)", [])?;
            current = 5;
        }
        if current < 6 {
            // The SKOS list. A promoted list gets a namespace and a
            // prefix, and each of its terms gets a fixed concept id, a notation
            // and other names. A glossary has none of these, so the new
            // columns start empty and nothing that exists changes.
            //
            // `used_concept_id` holds every concept id a list ever gave out,
            // and it keeps the row when the term is deleted. That is how a
            // concept id is never given to a second term.
            self.conn.execute_batch(
                r#"
ALTER TABLE knowledge_based_system ADD COLUMN namespace TEXT;
ALTER TABLE knowledge_based_system ADD COLUMN prefix TEXT;
ALTER TABLE term ADD COLUMN concept_id TEXT;
ALTER TABLE term ADD COLUMN notation TEXT;
ALTER TABLE term ADD COLUMN alt_labels TEXT NOT NULL DEFAULT '[]';
CREATE UNIQUE INDEX term_concept_id ON term (system_id, concept_id);
CREATE TABLE used_concept_id (
    system_id TEXT NOT NULL REFERENCES knowledge_based_system(id) ON DELETE CASCADE,
    concept_id TEXT NOT NULL,
    term_id TEXT NOT NULL,
    PRIMARY KEY (system_id, concept_id)
);
"#,
            )?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (6)", [])?;
            current = 6;
        }
        if current < 7 {
            // The first knowledge type is called a glossary now, and its type
            // id is `glossary`. Lists made before this carry the old id,
            // `terms-list`, in their row and in every saved version. Move both
            // over, so the history of a list says the same thing as the list.
            self.conn.execute_batch(
                r#"
UPDATE knowledge_based_system SET type = 'glossary' WHERE type = 'terms-list';
UPDATE version
   SET state_json = replace(state_json, '"type":"terms-list"', '"type":"glossary"')
 WHERE object_type = 'knowledge-based-system';
"#,
            )?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (7)", [])?;
            current = 7;
        }
        if current < 8 {
            // The tree. A term may sit below another term of the same list.
            // No term has a parent yet, so nothing that exists changes.
            self.conn.execute_batch(
                r#"
ALTER TABLE term ADD COLUMN parent_id TEXT;
CREATE INDEX term_parent_id ON term (system_id, parent_id);
"#,
            )?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (8)", [])?;
            current = 8;
        }
        if current < 9 {
            // The promoted type is called SKOS now, and its type id is `skos`.
            // Lists promoted before this carry the old id,
            // `controlled-vocabulary`, in their row and in every saved
            // version. Move both over.
            self.conn.execute_batch(
                r#"
UPDATE knowledge_based_system SET type = 'skos' WHERE type = 'controlled-vocabulary';
UPDATE version
   SET state_json = replace(state_json, '"type":"controlled-vocabulary"', '"type":"skos"')
 WHERE object_type = 'knowledge-based-system';
"#,
            )?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (9)", [])?;
            current = 9;
        }
        if current < 10 {
            // Archive. A person can put a list away without deleting it. No
            // list is archived yet, so nothing that exists changes.
            self.conn.execute_batch(
                r#"
ALTER TABLE knowledge_based_system ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
"#,
            )?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (10)", [])?;
        }
        Ok(())
    }

    /// Read one machine setting. Missing reads back as `None`, never an error,
    /// so a fresh database behaves the same as one that was set and cleared.
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        let value = self
            .conn
            .query_row(
                "SELECT value FROM setting WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn clear_setting(&self, key: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM setting WHERE key = ?1", params![key])?;
        Ok(())
    }

    /// Take a secret off this machine for good.
    ///
    /// A plain delete is not enough. SQLite leaves the old bytes sitting in the
    /// file until something else needs the page, so a key you thought you had
    /// removed can still be read straight out of the database with `strings`.
    /// So: write over it first, then delete the row, then rewrite the file.
    pub fn forget_secret(&self, key: &str) -> Result<()> {
        let length = self
            .setting(key)?
            .map(|value| value.len().max(64))
            .unwrap_or(0);
        if length > 0 {
            // Two passes of filler, so the original is not simply followed by a
            // same-length blank that hints at what was there.
            for filler in ['x', '0'] {
                let over: String = std::iter::repeat_n(filler, length).collect();
                self.set_setting(key, &over)?;
            }
            self.clear_setting(key)?;
        }
        // Rewrite the file so freed pages go with it. This runs even when there
        // was nothing to clear, because a key removed by an older version, or
        // by a plain delete, is still lying in the file waiting to be read.
        self.conn.execute_batch("VACUUM")?;
        Ok(())
    }

    fn migrate_to_generic_version_table(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
CREATE TABLE IF NOT EXISTS version (
    id TEXT PRIMARY KEY,
    object_id TEXT NOT NULL,
    object_type TEXT NOT NULL,
    version_number INTEGER NOT NULL,
    changed_at TEXT NOT NULL,
    state_json TEXT NOT NULL,
    user_id TEXT,
    UNIQUE (object_id, version_number)
);
"#,
        )?;
        let old_exists: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'knowledge_based_system_version'",
            [],
            |row| row.get(0),
        )?;
        if old_exists > 0 {
            self.conn.execute(
                r#"
INSERT OR IGNORE INTO version (id, object_id, object_type, version_number, changed_at, state_json, user_id)
SELECT id, knowledge_based_system_id, 'knowledge-based-system', version_number, changed_at, state_json, user_id
FROM knowledge_based_system_version
"#,
                [],
            )?;
            self.conn
                .execute("DROP TABLE knowledge_based_system_version", [])?;
        }
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64> {
        let version = self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?;
        Ok(version)
    }

    pub fn seed_lookups(&self) -> Result<()> {
        let rows = [
            (LIFECYCLE_DRAFT_ID, LIFECYCLE_DRAFT),
            (LIFECYCLE_PUBLISHED_ID, LIFECYCLE_PUBLISHED),
            (LIFECYCLE_DEPRECATION_ID, LIFECYCLE_DEPRECATION),
        ];
        for (id, name) in rows {
            self.conn.execute(
                "INSERT OR IGNORE INTO lifecycle_status (id, lifecycle_status_name) VALUES (?1, ?2)",
                params![id, name],
            )?;
        }
        Ok(())
    }

    pub fn clear_lookups(&self) -> Result<()> {
        self.conn.execute("DELETE FROM version", [])?;
        self.conn.execute("DELETE FROM term", [])?;
        self.conn.execute("DELETE FROM knowledge_based_system", [])?;
        self.conn.execute("DELETE FROM lifecycle_status", [])?;
        Ok(())
    }

    pub fn seed_test_data(&self) -> Result<TestData> {
        self.seed_lookups()?;
        let system = self.create_system(
            "Test terms",
            "The words a car workshop agreed on, used to try Conexus out.",
            TYPE_GLOSSARY,
            "en",
            LIFECYCLE_PUBLISHED_ID,
            Some("seed"),
        )?;
        let car = self.create_term(
            &system.id,
            "Car",
            "A road vehicle with four wheels that carries people.",
            LIFECYCLE_PUBLISHED_ID,
            Some("seed"),
        )?;
        let engine = self.create_term(
            &system.id,
            "Engine",
            "The machine that makes a car move.",
            LIFECYCLE_PUBLISHED_ID,
            Some("seed"),
        )?;
        let tire = self.create_term(
            &system.id,
            "Tire",
            "The rubber covering on a wheel that meets the road.",
            LIFECYCLE_PUBLISHED_ID,
            Some("seed"),
        )?;
        Ok(TestData {
            system_id: system.id,
            car_id: car.id,
            engine_id: engine.id,
            tire_id: tire.id,
        })
    }

    pub fn clear_test_data(&self) -> Result<()> {
        self.conn.execute("DELETE FROM version", [])?;
        self.conn.execute("DELETE FROM term", [])?;
        self.conn.execute("DELETE FROM knowledge_based_system", [])?;
        Ok(())
    }

    pub fn list_lifecycle_statuses(&self) -> Result<Vec<LifecycleStatus>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, lifecycle_status_name FROM lifecycle_status ORDER BY lifecycle_status_name")?;
        let rows = stmt.query_map([], |row| {
            Ok(LifecycleStatus {
                id: row.get(0)?,
                lifecycle_status_name: row.get(1)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn create_system(
        &self,
        name: &str,
        description: &str,
        system_type: &str,
        language: &str,
        lifecycle_status_id: &str,
        user_id: Option<&str>,
    ) -> Result<KnowledgeBasedSystem> {
        needed("name", name, LIMIT_NAME)?;
        optional("description", description, LIMIT_DESCRIPTION)?;
        needed("language", language, LIMIT_LANGUAGE)?;
        let system_type = crate::models::current_type_id(system_type);
        // A SKOS list needs a namespace and a concept id for every
        // term, and promotion is the one place that sets them. So it is never
        // made directly.
        if system_type == TYPE_SKOS {
            return Err(ConexusError::Invalid(
                "type",
                "a SKOS list is not made directly. Make a glossary, then promote it"
                    .into(),
            ));
        }
        // A taxonomy is a glossary with a tree, so it starts as a glossary too.
        if system_type == TYPE_TAXONOMY {
            return Err(ConexusError::Invalid(
                "type",
                "a taxonomy is not made directly. Make a glossary, then put one term below another"
                    .into(),
            ));
        }
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO knowledge_based_system
                (id, knowledge_based_system_name, description, type, supported_language, lifecycle_status_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, name, description, system_type, language, lifecycle_status_id],
        )?;
        let system = self.get_system(&id)?;
        self.record_version(
            &system.id,
            OBJECT_KNOWLEDGE_BASED_SYSTEM,
            serde_json::to_string(&system)?,
            user_id,
        )?;
        Ok(system)
    }

    pub fn get_system(&self, id: &str) -> Result<KnowledgeBasedSystem> {
        let row = self
            .conn
            .query_row(
                &format!("SELECT {SYSTEM_COLUMNS} FROM knowledge_based_system WHERE id = ?1"),
                params![id],
                system_from_row,
            )
            .optional()?;
        row.ok_or(ConexusError::NotFound)
    }

    pub fn list_systems(&self) -> Result<Vec<KnowledgeBasedSystem>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {SYSTEM_COLUMNS} FROM knowledge_based_system
             ORDER BY knowledge_based_system_name"
        ))?;
        let rows = stmt.query_map([], system_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_system(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
        long_description: Option<&str>,
        language: Option<&str>,
        lifecycle_status_id: Option<&str>,
        user_id: Option<&str>,
    ) -> Result<KnowledgeBasedSystem> {
        let current = self.get_system(id)?;
        // Check what the caller sent, not what is already stored. A field that
        // was written when a limit was longer stays as it is, and does not
        // stand in the way of changing something else.
        if let Some(value) = name {
            needed("name", value, LIMIT_NAME)?;
        }
        if let Some(value) = description {
            optional("short description", value, LIMIT_DESCRIPTION)?;
        }
        if let Some(value) = long_description {
            optional("detailed description", value, LIMIT_LONG_DESCRIPTION)?;
        }
        if let Some(value) = language {
            needed("language", value, LIMIT_LANGUAGE)?;
        }
        let name = name.unwrap_or(&current.knowledge_based_system_name);
        let description = description.unwrap_or(&current.description);
        let long_description = long_description.unwrap_or(&current.long_description);
        let language = language.unwrap_or(&current.supported_language);
        let lifecycle_status_id = lifecycle_status_id.unwrap_or(&current.lifecycle_status_id);
        self.conn.execute(
            "UPDATE knowledge_based_system
             SET knowledge_based_system_name = ?1, description = ?2, long_description = ?3,
                 supported_language = ?4, lifecycle_status_id = ?5
             WHERE id = ?6",
            params![
                name,
                description,
                long_description,
                language,
                lifecycle_status_id,
                id
            ],
        )?;
        let system = self.get_system(id)?;
        self.record_version(
            &system.id,
            OBJECT_KNOWLEDGE_BASED_SYSTEM,
            serde_json::to_string(&system)?,
            user_id,
        )?;
        Ok(system)
    }

    /// Put a list away, or bring it back. An archived list keeps its terms
    /// and its history: nothing is deleted. The change is a version, so the
    /// history says who archived the list and who restored it.
    pub fn set_system_archived(
        &self,
        id: &str,
        archived: bool,
        user_id: Option<&str>,
    ) -> Result<KnowledgeBasedSystem> {
        let current = self.get_system(id)?;
        if current.archived == archived {
            return Ok(current);
        }
        self.conn.execute(
            "UPDATE knowledge_based_system SET archived = ?1 WHERE id = ?2",
            params![archived, id],
        )?;
        let system = self.get_system(id)?;
        self.record_version(
            &system.id,
            OBJECT_KNOWLEDGE_BASED_SYSTEM,
            serde_json::to_string(&system)?,
            user_id,
        )?;
        Ok(system)
    }

    pub fn delete_system(&self, id: &str) -> Result<()> {
        self.get_system(id)?;
        self.conn.execute(
            "DELETE FROM version WHERE object_id = ?1 OR object_id IN (SELECT id FROM term WHERE system_id = ?1)",
            params![id],
        )?;
        let changed = self
            .conn
            .execute("DELETE FROM knowledge_based_system WHERE id = ?1", params![id])?;
        if changed == 0 {
            return Err(ConexusError::NotFound);
        }
        Ok(())
    }

    /// The system, if it is a type that holds terms. Both a glossary and a
    /// SKOS list do.
    pub(crate) fn require_holds_terms(&self, system_id: &str) -> Result<KnowledgeBasedSystem> {
        let system = self.get_system(system_id)?;
        if !holds_terms(&system.system_type) {
            return Err(ConexusError::NotGlossary);
        }
        Ok(system)
    }

    /// Add a term with a word, a definition and a status. On a SKOS list the
    /// term gets a concept id made from its word.
    pub fn create_term(
        &self,
        system_id: &str,
        word: &str,
        definition: &str,
        lifecycle_status_id: &str,
        user_id: Option<&str>,
    ) -> Result<Term> {
        self.create_term_with(
            system_id,
            &NewTerm {
                word: word.to_string(),
                definition: definition.to_string(),
                lifecycle_status_id: Some(lifecycle_status_id.to_string()),
                ..NewTerm::default()
            },
            user_id,
        )
    }

    /// Add a term, with everything a caller may say about it.
    ///
    /// A term on a SKOS list must have a concept id. A caller that
    /// sends none gets one made from the word. A concept id that is in use, or
    /// that a deleted term had, is refused.
    pub fn create_term_with(
        &self,
        system_id: &str,
        new: &NewTerm,
        user_id: Option<&str>,
    ) -> Result<Term> {
        let system = self.require_holds_terms(system_id)?;
        needed("word", &new.word, LIMIT_WORD)?;
        needed("definition", &new.definition, LIMIT_DEFINITION)?;
        let status = new
            .lifecycle_status_id
            .as_deref()
            .unwrap_or(LIFECYCLE_DRAFT_ID);
        let id = Uuid::new_v4().to_string();

        let mut concept_id: Option<String> = None;
        let mut notation: Option<String> = None;
        let mut alt_labels: Vec<String> = Vec::new();
        if system.system_type == TYPE_SKOS {
            let chosen = match filled(new.concept_id.as_deref()) {
                Some(sent) => {
                    check_concept_id(sent)
                        .map_err(|why| ConexusError::Invalid("concept_id", why))?;
                    if self.concept_id_used(system_id, sent, None)? {
                        return Err(ConexusError::ConceptIdTaken(sent.to_string()));
                    }
                    sent.to_string()
                }
                None => self.suggest_concept_id(system_id, &new.word, None)?,
            };
            notation = match new.notation.as_deref() {
                // Not sent: the notation starts as prefix.concept_id.
                None => Some(default_notation(&system, &chosen)),
                // Sent: use it. Sent blank: the term has no notation.
                Some(sent) => {
                    optional("notation", sent, LIMIT_NOTATION)?;
                    filled(Some(sent)).map(str::to_string)
                }
            };
            alt_labels = clean_alt_labels(new.alt_labels.as_deref().unwrap_or(&[]))?;
            self.check_labels(system_id, None, &new.word, &alt_labels)?;
            concept_id = Some(chosen);
        } else if new.concept_id.is_some() || new.notation.is_some() {
            return Err(ConexusError::NotSkos);
        } else if system.system_type == TYPE_THESAURUS {
            // A thesaurus holds the other words people use for a term.
            alt_labels = clean_alt_labels(new.alt_labels.as_deref().unwrap_or(&[]))?;
            self.check_labels(system_id, None, &new.word, &alt_labels)?;
        } else if new.alt_labels.is_some() {
            return Err(ConexusError::NotSkos);
        }
        let parent_id = filled(new.parent_id.as_deref()).map(str::to_string);
        if let Some(parent_id) = &parent_id {
            self.check_parent(system_id, None, parent_id)?;
        }

        let tx = self.conn.unchecked_transaction()?;
        let insert = self.conn.execute(
            "INSERT INTO term
                (id, system_id, word, definition, lifecycle_status_id,
                 concept_id, notation, alt_labels, parent_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id,
                system_id,
                new.word,
                new.definition,
                status,
                concept_id,
                notation,
                serde_json::to_string(&alt_labels)?,
                parent_id
            ],
        );
        match insert {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(info, _))
                if info.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                return Err(ConexusError::DuplicateWord);
            }
            Err(err) => return Err(err.into()),
        }
        if let Some(concept_id) = &concept_id {
            self.mark_concept_id_used(system_id, concept_id, &id)?;
        }
        let term = self.get_term(system_id, &id)?;
        self.record_version(&term.id, OBJECT_TERM, serde_json::to_string(&term)?, user_id)?;
        if term.parent_id.is_some() {
            self.sync_tree_type(system_id, user_id)?;
        }
        tx.commit()?;
        Ok(term)
    }

    pub fn get_term(&self, system_id: &str, term_id: &str) -> Result<Term> {
        let row = self
            .conn
            .query_row(
                &format!("SELECT {TERM_COLUMNS} FROM term WHERE id = ?1 AND system_id = ?2"),
                params![term_id, system_id],
                term_from_row,
            )
            .optional()?;
        row.ok_or(ConexusError::NotFound)
    }

    pub fn get_term_by_word(&self, system_id: &str, word: &str) -> Result<Term> {
        self.require_holds_terms(system_id)?;
        let row = self
            .conn
            .query_row(
                &format!("SELECT {TERM_COLUMNS} FROM term WHERE system_id = ?1 AND word = ?2"),
                params![system_id, word],
                term_from_row,
            )
            .optional()?;
        row.ok_or(ConexusError::NotFound)
    }

    pub fn list_terms(&self, system_id: &str) -> Result<Vec<Term>> {
        self.get_system(system_id)?;
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {TERM_COLUMNS} FROM term WHERE system_id = ?1 ORDER BY word"
        ))?;
        let rows = stmt.query_map(params![system_id], term_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Change the word, the definition, or the status of a term.
    pub fn update_term(
        &self,
        system_id: &str,
        term_id: &str,
        word: Option<&str>,
        definition: Option<&str>,
        lifecycle_status_id: Option<&str>,
        user_id: Option<&str>,
    ) -> Result<Term> {
        self.update_term_with(
            system_id,
            term_id,
            &TermPatch {
                word: word.map(str::to_string),
                definition: definition.map(str::to_string),
                lifecycle_status_id: lifecycle_status_id.map(str::to_string),
                ..TermPatch::default()
            },
            user_id,
        )
    }

    /// Change a term, with everything a caller may change. Only the fields
    /// that are sent change.
    ///
    /// The notation and the other names exist only on a SKOS list.
    /// The concept id is fixed: sending the one the term already has is fine,
    /// and sending a different one is refused.
    pub fn update_term_with(
        &self,
        system_id: &str,
        term_id: &str,
        patch: &TermPatch,
        user_id: Option<&str>,
    ) -> Result<Term> {
        let system = self.require_holds_terms(system_id)?;
        let current = self.get_term(system_id, term_id)?;
        let vocabulary = system.system_type == TYPE_SKOS;
        if let Some(value) = &patch.word {
            needed("word", value, LIMIT_WORD)?;
        }
        if let Some(value) = &patch.definition {
            needed("definition", value, LIMIT_DEFINITION)?;
        }
        // A SKOS list and a thesaurus hold other names for a term.
        let names = vocabulary || system.system_type == TYPE_THESAURUS;
        if (!vocabulary && (patch.concept_id.is_some() || patch.notation.is_some()))
            || (!names && patch.alt_labels.is_some())
        {
            return Err(ConexusError::NotSkos);
        }
        if let Some(sent) = &patch.concept_id {
            if filled(Some(sent)) != current.concept_id.as_deref() {
                return Err(ConexusError::ConceptIdFixed);
            }
        }
        let word = patch.word.as_deref().unwrap_or(&current.word);
        let definition = patch.definition.as_deref().unwrap_or(&current.definition);
        let lifecycle_status_id = patch
            .lifecycle_status_id
            .as_deref()
            .unwrap_or(&current.lifecycle_status_id);
        let notation = match &patch.notation {
            None => current.notation.clone(),
            Some(sent) => {
                optional("notation", sent, LIMIT_NOTATION)?;
                filled(Some(sent)).map(str::to_string)
            }
        };
        let alt_labels = match &patch.alt_labels {
            None => current.alt_labels.clone(),
            Some(sent) => clean_alt_labels(sent)?,
        };
        if names && (patch.word.is_some() || patch.alt_labels.is_some()) {
            self.check_labels(system_id, Some(term_id), word, &alt_labels)?;
        }
        let parent_id = match &patch.parent_id {
            None => current.parent_id.clone(),
            Some(sent) => {
                let parent_id = filled(Some(sent)).map(str::to_string);
                if let Some(parent_id) = &parent_id {
                    self.check_parent(system_id, Some(term_id), parent_id)?;
                }
                parent_id
            }
        };
        let tx = self.conn.unchecked_transaction()?;
        let update = self.conn.execute(
            "UPDATE term
             SET word = ?1, definition = ?2, lifecycle_status_id = ?3,
                 notation = ?4, alt_labels = ?5, parent_id = ?6
             WHERE id = ?7 AND system_id = ?8",
            params![
                word,
                definition,
                lifecycle_status_id,
                notation,
                serde_json::to_string(&alt_labels)?,
                parent_id,
                term_id,
                system_id
            ],
        );
        match update {
            Ok(0) => return Err(ConexusError::NotFound),
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(info, _))
                if info.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                return Err(ConexusError::DuplicateWord);
            }
            Err(err) => return Err(err.into()),
        }
        let term = self.get_term(system_id, term_id)?;
        self.record_version(
            &term.id,
            OBJECT_TERM,
            serde_json::to_string(&term)?,
            user_id,
        )?;
        if patch.parent_id.is_some() {
            self.sync_tree_type(system_id, user_id)?;
        }
        tx.commit()?;
        Ok(term)
    }

    /// Can this term go below that parent? The parent must be a term of the
    /// same list. A term cannot be its own parent, and it cannot go below one
    /// of the terms that are below it, because that makes a circle.
    fn check_parent(&self, system_id: &str, term_id: Option<&str>, parent_id: &str) -> Result<()> {
        let parent = match self.get_term(system_id, parent_id) {
            Ok(parent) => parent,
            Err(ConexusError::NotFound) => {
                return Err(ConexusError::Invalid(
                    "parent_id",
                    "the parent is not a term in this list".into(),
                ))
            }
            Err(err) => return Err(err),
        };
        let Some(term_id) = term_id else {
            return Ok(());
        };
        if parent.id == term_id {
            return Err(ConexusError::Invalid(
                "parent_id",
                "a term cannot be its own parent".into(),
            ));
        }
        let mut above = parent.parent_id;
        // A tree is never deeper than its number of terms. The count stops
        // the walk if stored data ever holds a circle.
        let mut steps = 0;
        while let Some(id) = above {
            if id == term_id {
                return Err(ConexusError::Invalid(
                    "parent_id",
                    "a term cannot go below a term that is below it".into(),
                ));
            }
            steps += 1;
            if steps > 10_000 {
                break;
            }
            above = self.get_term(system_id, &id)?.parent_id;
        }
        Ok(())
    }

    /// Keep the type of a list true to its terms. A glossary where a term has
    /// a parent is a taxonomy. A taxonomy where no term has a parent is a
    /// glossary again. A SKOS list keeps its type: it may have a
    /// tree or not.
    fn sync_tree_type(&self, system_id: &str, user_id: Option<&str>) -> Result<()> {
        let system = self.get_system(system_id)?;
        let with_parent: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM term WHERE system_id = ?1 AND parent_id IS NOT NULL",
            params![system_id],
            |row| row.get(0),
        )?;
        let next = match (system.system_type.as_str(), with_parent > 0) {
            (TYPE_GLOSSARY, true) => TYPE_TAXONOMY,
            (TYPE_TAXONOMY, false) => TYPE_GLOSSARY,
            _ => return Ok(()),
        };
        self.conn.execute(
            "UPDATE knowledge_based_system SET type = ?1 WHERE id = ?2",
            params![next, system_id],
        )?;
        let system = self.get_system(system_id)?;
        self.record_version(
            &system.id,
            OBJECT_KNOWLEDGE_BASED_SYSTEM,
            serde_json::to_string(&system)?,
            user_id,
        )?;
        Ok(())
    }

    /// Delete a term. The terms below it move up to its parent, or to the top
    /// of the tree if it had none. On a SKOS list its concept id stays in the
    /// list of used ids, so no other term can ever take it.
    pub fn delete_term(
        &self,
        system_id: &str,
        term_id: &str,
        user_id: Option<&str>,
    ) -> Result<()> {
        self.require_holds_terms(system_id)?;
        let term = self.get_term(system_id, term_id)?;
        let tx = self.conn.unchecked_transaction()?;
        self.record_version(&term.id, OBJECT_TERM, serde_json::to_string(&term)?, user_id)?;
        self.conn.execute(
            "UPDATE term SET parent_id = ?1 WHERE system_id = ?2 AND parent_id = ?3",
            params![term.parent_id, system_id, term_id],
        )?;
        self.conn.execute(
            "DELETE FROM term WHERE id = ?1 AND system_id = ?2",
            params![term_id, system_id],
        )?;
        self.sync_tree_type(system_id, user_id)?;
        tx.commit()?;
        Ok(())
    }

    /* ---------- concept ids and other names ---------- */

    /// Has this list ever given this concept id to a term? `except` names a
    /// term that may have it: a term keeps its own id, also after a delete and
    /// a restore.
    pub(crate) fn concept_id_used(
        &self,
        system_id: &str,
        concept_id: &str,
        except: Option<&str>,
    ) -> Result<bool> {
        let owner: Option<String> = self
            .conn
            .query_row(
                "SELECT term_id FROM used_concept_id WHERE system_id = ?1 AND concept_id = ?2",
                params![system_id, concept_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(match owner {
            None => false,
            Some(owner) => Some(owner.as_str()) != except,
        })
    }

    pub(crate) fn mark_concept_id_used(
        &self,
        system_id: &str,
        concept_id: &str,
        term_id: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO used_concept_id (system_id, concept_id, term_id)
             VALUES (?1, ?2, ?3)",
            params![system_id, concept_id, term_id],
        )?;
        Ok(())
    }

    /// The concept id Conexus suggests for a word on a SKOS list:
    /// the word in lowercase with underscores, and a number on the end if that
    /// id was used before. A word with nothing to make an id from is refused,
    /// and the caller must send one.
    pub fn suggest_concept_id(
        &self,
        system_id: &str,
        word: &str,
        except: Option<&str>,
    ) -> Result<String> {
        let base = concept_id_from_word(word);
        if check_concept_id(&base).is_err() {
            return Err(ConexusError::Invalid(
                "concept_id",
                format!(
                    "the word {word} cannot make a concept id. Send one: lowercase letters, \\
                     digits and underscores, starting with a letter"
                ),
            ));
        }
        if !self.concept_id_used(system_id, &base, except)? {
            return Ok(base);
        }
        let mut number = 2;
        loop {
            let suffix = format!("_{number}");
            let room = crate::models::LIMIT_CONCEPT_ID - suffix.len();
            let stem: String = base.chars().take(room).collect();
            let candidate = format!("{stem}{suffix}");
            if !self.concept_id_used(system_id, &candidate, except)? {
                return Ok(candidate);
            }
            number += 1;
        }
    }

    /// The rule for other names: one may not repeat the word of its own term,
    /// or the word of any other term in the list. The check runs both ways, so
    /// a word cannot be changed to something that is already another name.
    fn check_labels(
        &self,
        system_id: &str,
        term_id: Option<&str>,
        word: &str,
        alt_labels: &[String],
    ) -> Result<()> {
        for label in alt_labels {
            if same_label(label, word) {
                return Err(ConexusError::LabelTaken(label.clone()));
            }
        }
        for other in self.list_terms(system_id)? {
            if Some(other.id.as_str()) == term_id {
                continue;
            }
            for label in alt_labels {
                if same_label(label, &other.word) {
                    return Err(ConexusError::LabelTaken(label.clone()));
                }
            }
            for label in &other.alt_labels {
                if same_label(label, word) {
                    return Err(ConexusError::LabelTaken(word.to_string()));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn record_version(
        &self,
        object_id: &str,
        object_type: &str,
        state_json: String,
        user_id: Option<&str>,
    ) -> Result<()> {
        let next: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(version_number), 0) + 1
             FROM version
             WHERE object_id = ?1",
            params![object_id],
            |row| row.get(0),
        )?;
        let id = Uuid::new_v4().to_string();
        let changed_at = chrono::Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO version
                (id, object_id, object_type, version_number, changed_at, state_json, user_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, object_id, object_type, next, changed_at, state_json, user_id],
        )?;
        Ok(())
    }

    pub fn latest_version_number(&self, object_id: &str) -> Result<i64> {
        let number = self.conn.query_row(
            "SELECT COALESCE(MAX(version_number), 0)
             FROM version
             WHERE object_id = ?1",
            params![object_id],
            |row| row.get(0),
        )?;
        Ok(number)
    }

    pub fn list_versions(&self, object_id: &str) -> Result<Vec<crate::models::VersionRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, object_id, object_type, version_number, changed_at, state_json, user_id
             FROM version WHERE object_id = ?1 ORDER BY version_number",
        )?;
        let rows = stmt.query_map(params![object_id], |row| {
            Ok(crate::models::VersionRow {
                id: row.get(0)?,
                object_id: row.get(1)?,
                object_type: row.get(2)?,
                version_number: row.get(3)?,
                changed_at: row.get(4)?,
                state_json: row.get(5)?,
                user_id: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn lifecycle_name(&self, lifecycle_status_id: &str) -> Result<String> {
        let name = self
            .conn
            .query_row(
                "SELECT lifecycle_status_name FROM lifecycle_status WHERE id = ?1",
                params![lifecycle_status_id],
                |row| row.get(0),
            )
            .optional()?;
        name.ok_or(ConexusError::NotFound)
    }

    pub fn restore_version(
        &self,
        object_id: &str,
        version_number: i64,
        user_id: Option<&str>,
    ) -> Result<()> {
        let (object_type, state_json): (String, String) = self
            .conn
            .query_row(
                "SELECT object_type, state_json FROM version
                 WHERE object_id = ?1 AND version_number = ?2",
                params![object_id, version_number],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(ConexusError::NotFound)?;
        match object_type.as_str() {
            OBJECT_TERM => {
                let term: Term = serde_json::from_str(&state_json)?;
                let system = self.require_holds_terms(&term.system_id)?;
                let vocabulary = system.system_type == TYPE_SKOS;
                // A restore puts back what that version held: the word, the
                // definition, the status and the other names. A version from
                // before promotion held no other names, so the term goes back
                // to none. The notation goes back only when the version is
                // from after promotion, because before that there was none to
                // put back and the term must keep the one it has.
                let knows_concept = vocabulary && term.concept_id.is_some();
                match self.get_term(&term.system_id, &term.id) {
                    Ok(_) => {
                        // The concept id is fixed, so a restore never moves it.
                        self.update_term_with(
                            &term.system_id,
                            &term.id,
                            &TermPatch {
                                word: Some(term.word.clone()),
                                definition: Some(term.definition.clone()),
                                lifecycle_status_id: Some(term.lifecycle_status_id.clone()),
                                concept_id: None,
                                notation: knows_concept
                                    .then(|| term.notation.clone().unwrap_or_default()),
                                alt_labels: vocabulary.then(|| term.alt_labels.clone()),
                                // A restore does not move a term in the tree.
                                parent_id: None,
                            },
                            user_id,
                        )?;
                    }
                    Err(ConexusError::NotFound) => {
                        // The term was deleted. Put it back as a new row with
                        // its old id.
                        let mut restored = term.clone();
                        // It comes back at the top of the tree.
                        restored.parent_id = None;
                        if vocabulary {
                            // It keeps the concept id it had. A term deleted
                            // before promotion never had one, so it gets one
                            // now, the same way a new term does.
                            let kept = term.concept_id.as_deref().filter(|id| {
                                check_concept_id(id).is_ok()
                                    && !self
                                        .concept_id_used(&term.system_id, id, Some(&term.id))
                                        .unwrap_or(true)
                            });
                            let concept_id = match kept {
                                Some(id) => id.to_string(),
                                None => self.suggest_concept_id(
                                    &term.system_id,
                                    &term.word,
                                    Some(&term.id),
                                )?,
                            };
                            if !knows_concept {
                                restored.notation = Some(default_notation(&system, &concept_id));
                            }
                            restored.alt_labels = clean_alt_labels(&restored.alt_labels)?;
                            self.check_labels(
                                &term.system_id,
                                Some(&term.id),
                                &restored.word,
                                &restored.alt_labels,
                            )?;
                            restored.concept_id = Some(concept_id);
                        } else {
                            restored.concept_id = None;
                            restored.notation = None;
                            restored.alt_labels = Vec::new();
                        }
                        let tx = self.conn.unchecked_transaction()?;
                        let insert = self.conn.execute(
                            "INSERT INTO term
                                (id, system_id, word, definition, lifecycle_status_id,
                                 concept_id, notation, alt_labels)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                            params![
                                restored.id,
                                restored.system_id,
                                restored.word,
                                restored.definition,
                                restored.lifecycle_status_id,
                                restored.concept_id,
                                restored.notation,
                                serde_json::to_string(&restored.alt_labels)?
                            ],
                        );
                        match insert {
                            Ok(_) => {}
                            // The word was given to another term while this
                            // one was deleted.
                            Err(rusqlite::Error::SqliteFailure(info, _))
                                if info.code == rusqlite::ErrorCode::ConstraintViolation =>
                            {
                                return Err(ConexusError::DuplicateWord);
                            }
                            Err(err) => return Err(err.into()),
                        }
                        if let Some(concept_id) = &restored.concept_id {
                            self.mark_concept_id_used(
                                &restored.system_id,
                                concept_id,
                                &restored.id,
                            )?;
                        }
                        self.record_version(
                            &restored.id,
                            OBJECT_TERM,
                            serde_json::to_string(&restored)?,
                            user_id,
                        )?;
                        tx.commit()?;
                    }
                    Err(err) => return Err(err),
                }
            }
            OBJECT_KNOWLEDGE_BASED_SYSTEM => {
                let system: KnowledgeBasedSystem = serde_json::from_str(&state_json)?;
                self.update_system(
                    &system.id,
                    Some(&system.knowledge_based_system_name),
                    Some(&system.description),
                    Some(&system.long_description),
                    Some(&system.supported_language),
                    Some(&system.lifecycle_status_id),
                    user_id,
                )?;
            }
            _ => return Err(ConexusError::UnknownObjectType),
        }
        Ok(())
    }
}
