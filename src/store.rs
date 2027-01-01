use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::dictionary::{
    connector_by_id, DictionaryEntry, SourceReference, CONNECTOR_PERSONAL,
};
use crate::error::{ConexusError, Result};
use crate::models::{
    holds_terms, Author, KnowledgeBasedSystem, LifecycleStatus, NewTerm, SearchHit,
    StoredDictionaryEntry, Term, TermPatch, TestData, AUTHOR_ORGANIZATION, AUTHOR_PERSON,
    AUTHOR_STANDARDS_BODY, LIFECYCLE_DEPRECATION, LIFECYCLE_DEPRECATION_ID, LIFECYCLE_DRAFT,
    LIFECYCLE_DRAFT_ID, LIFECYCLE_PUBLISHED, LIFECYCLE_PUBLISHED_ID, LIMIT_ALT_LABEL,
    LIMIT_ALT_LABELS, LIMIT_AUTHOR_NAME, LIMIT_AUTHOR_NOTES, LIMIT_DEFINITION,
    LIMIT_DESCRIPTION, LIMIT_LANGUAGE, LIMIT_LONG_DESCRIPTION, LIMIT_NAME, LIMIT_NOTATION,
    LIMIT_SOURCE_PUBLISHER, LIMIT_SOURCE_REFERENCE, LIMIT_SOURCE_URL, LIMIT_STRATEGY,
    LIMIT_WORD, OBJECT_AUTHOR, OBJECT_KNOWLEDGE_BASED_SYSTEM, OBJECT_TERM, ORIGIN_EXTERNAL,
    ORIGIN_INTERNAL, TYPE_GLOSSARY, TYPE_SKOS, TYPE_TAXONOMY, TYPE_THESAURUS,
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
     type, supported_language, lifecycle_status_id, namespace, prefix, archived, \
     glossary_id, taxonomy_hierarchy_strategy, origin, author_id, source_url, \
     source_publisher, source_reference";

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
        glossary_id: row.get(10)?,
        taxonomy_hierarchy_strategy: row.get(11)?,
        origin: row.get(12)?,
        author_id: row.get(13)?,
        source_url: row.get(14)?,
        source_publisher: row.get(15)?,
        source_reference: row.get(16)?,
    })
}

fn author_from_row(row: &rusqlite::Row) -> rusqlite::Result<Author> {
    Ok(Author {
        id: row.get(0)?,
        name: row.get(1)?,
        author_type: row.get(2)?,
        url: row.get(3)?,
        notes: row.get(4)?,
    })
}

fn check_origin(origin: &str) -> Result<&str> {
    let origin = origin.trim();
    if origin == ORIGIN_INTERNAL || origin == ORIGIN_EXTERNAL {
        Ok(origin)
    } else {
        Err(ConexusError::Invalid(
            "origin",
            "origin must be internal or external".into(),
        ))
    }
}

fn check_author_type(author_type: &str) -> Result<&str> {
    let author_type = author_type.trim();
    if author_type == AUTHOR_PERSON
        || author_type == AUTHOR_ORGANIZATION
        || author_type == AUTHOR_STANDARDS_BODY
    {
        Ok(author_type)
    } else {
        Err(ConexusError::Invalid(
            "author_type",
            "author_type must be person, organization, or standards-body".into(),
        ))
    }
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

/// What a caller hears when it puts a term below another term in a glossary.
fn no_tree_in_a_glossary() -> ConexusError {
    ConexusError::Invalid(
        "parent_id",
        "a glossary has no tree. Make a taxonomy from the glossary, then set the parent there"
            .into(),
    )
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
            current = 10;
        }
        if current < 11 {
            // A taxonomy is its own object now. It points at a glossary, it
            // has one sentence that says its grouping rule, and it has its
            // own tree. So one glossary can have many taxonomies.
            //
            // Before this, a taxonomy was the glossary itself with a parent
            // on its terms. Each of those lists becomes a glossary again, and
            // its tree moves to a new taxonomy that points at it. The new
            // taxonomy has no sentence yet. The editor asks for one.
            let tx = self.conn.unchecked_transaction()?;
            self.conn.execute_batch(
                r#"
ALTER TABLE knowledge_based_system ADD COLUMN glossary_id TEXT;
ALTER TABLE knowledge_based_system ADD COLUMN taxonomy_hierarchy_strategy TEXT;
CREATE TABLE taxonomy_parent (
    taxonomy_id TEXT NOT NULL REFERENCES knowledge_based_system(id) ON DELETE CASCADE,
    term_id TEXT NOT NULL REFERENCES term(id) ON DELETE CASCADE,
    parent_id TEXT,
    PRIMARY KEY (taxonomy_id, term_id)
);
CREATE INDEX taxonomy_parent_parent ON taxonomy_parent (taxonomy_id, parent_id);
"#,
            )?;
            let old: Vec<(String, String)> = {
                let mut stmt = self.conn.prepare(
                    "SELECT id, knowledge_based_system_name FROM knowledge_based_system
                     WHERE type = 'taxonomy'",
                )?;
                let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            for (glossary_id, name) in old {
                let taxonomy_id = Uuid::new_v4().to_string();
                let name: String = format!("{name} taxonomy").chars().take(LIMIT_NAME).collect();
                self.conn.execute(
                    "INSERT INTO knowledge_based_system
                        (id, knowledge_based_system_name, description, long_description, type,
                         supported_language, lifecycle_status_id, glossary_id,
                         taxonomy_hierarchy_strategy, archived)
                     SELECT ?1, ?2, description, '', 'taxonomy', supported_language,
                            lifecycle_status_id, id, '', archived
                     FROM knowledge_based_system WHERE id = ?3",
                    params![taxonomy_id, name, glossary_id],
                )?;
                self.conn.execute(
                    "INSERT INTO taxonomy_parent (taxonomy_id, term_id, parent_id)
                     SELECT ?1, id, parent_id FROM term
                     WHERE system_id = ?2 AND parent_id IS NOT NULL",
                    params![taxonomy_id, glossary_id],
                )?;
                self.conn.execute(
                    "UPDATE term SET parent_id = NULL WHERE system_id = ?1",
                    params![glossary_id],
                )?;
                self.conn.execute(
                    "UPDATE knowledge_based_system SET type = 'glossary' WHERE id = ?1",
                    params![glossary_id],
                )?;
                for id in [&glossary_id, &taxonomy_id] {
                    // Read only the columns that exist at this point in the
                    // migration. Later columns (origin, author, source) are
                    // not on the table yet.
                    let system = self.conn.query_row(
                        "SELECT id, knowledge_based_system_name, description, long_description,
                                type, supported_language, lifecycle_status_id, namespace, prefix,
                                archived, glossary_id, taxonomy_hierarchy_strategy
                         FROM knowledge_based_system WHERE id = ?1",
                        params![id],
                        |row| {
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
                                glossary_id: row.get(10)?,
                                taxonomy_hierarchy_strategy: row.get(11)?,
                                origin: ORIGIN_INTERNAL.to_string(),
                                author_id: None,
                                source_url: None,
                                source_publisher: None,
                                source_reference: None,
                            })
                        },
                    )?;
                    self.record_version(
                        id,
                        OBJECT_KNOWLEDGE_BASED_SYSTEM,
                        serde_json::to_string(&system)?,
                        None,
                    )?;
                }
            }
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (11)", [])?;
            tx.commit()?;
            current = 11;
        }
        if current < 12 {
            // The ready-made taxonomy hierarchy strategies. A person selects
            // one for a taxonomy or writes a sentence of their own, and a
            // person can add to this list.
            let tx = self.conn.unchecked_transaction()?;
            self.conn.execute_batch(
                r#"
CREATE TABLE strategy_choice (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    sentence TEXT NOT NULL,
    position INTEGER NOT NULL
);
"#,
            )?;
            for (position, (name, sentence)) in
                crate::models::STRATEGY_CHOICES.iter().enumerate()
            {
                self.conn.execute(
                    "INSERT INTO strategy_choice (id, name, sentence, position)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![Uuid::new_v4().to_string(), name, sentence, position as i64],
                )?;
            }
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (12)", [])?;
            tx.commit()?;
            current = 12;
        }
        if current < 13 {
            // Dictionary connectors, imported definition provenance, authors,
            // and glossary origin or source fields. Existing glossaries stay
            // internal and keep working with no picker visit.
            let tx = self.conn.unchecked_transaction()?;
            self.conn.execute_batch(
                r#"
CREATE TABLE author (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    author_type TEXT NOT NULL,
    url TEXT,
    notes TEXT NOT NULL DEFAULT ''
);
CREATE TABLE glossary_connector (
    system_id TEXT NOT NULL REFERENCES knowledge_based_system(id) ON DELETE CASCADE,
    connector_id TEXT NOT NULL,
    PRIMARY KEY (system_id, connector_id)
);
CREATE TABLE dictionary_entry (
    id TEXT PRIMARY KEY,
    system_id TEXT NOT NULL REFERENCES knowledge_based_system(id) ON DELETE CASCADE,
    connector_id TEXT NOT NULL,
    word TEXT NOT NULL,
    word_key TEXT NOT NULL,
    sense_id TEXT NOT NULL,
    part_of_speech TEXT,
    ordinal INTEGER NOT NULL,
    definition TEXT NOT NULL,
    source_json TEXT NOT NULL,
    term_id TEXT REFERENCES term(id) ON DELETE SET NULL,
    UNIQUE (system_id, connector_id, word_key, sense_id)
);
CREATE INDEX dictionary_entry_word ON dictionary_entry (system_id, word_key);
ALTER TABLE knowledge_based_system ADD COLUMN origin TEXT NOT NULL DEFAULT 'internal';
ALTER TABLE knowledge_based_system ADD COLUMN author_id TEXT;
ALTER TABLE knowledge_based_system ADD COLUMN source_url TEXT;
ALTER TABLE knowledge_based_system ADD COLUMN source_publisher TEXT;
ALTER TABLE knowledge_based_system ADD COLUMN source_reference TEXT;
"#,
            )?;
            // Existing glossaries and thesauri start with the personal
            // connector so local authoring keeps working without a picker
            // visit.
            let systems: Vec<String> = {
                let mut stmt = self.conn.prepare(
                    "SELECT id FROM knowledge_based_system
                     WHERE type IN ('glossary', 'thesaurus', 'skos')",
                )?;
                let rows = stmt.query_map([], |row| row.get(0))?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            for system_id in systems {
                self.conn.execute(
                    "INSERT OR IGNORE INTO glossary_connector (system_id, connector_id)
                     VALUES (?1, ?2)",
                    params![system_id, CONNECTOR_PERSONAL],
                )?;
            }
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (13)", [])?;
            tx.commit()?;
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
            "A wheeled vehicle that moves independently, with at least three wheels, powered mechanically, steered by a driver and mostly for personal transportation.",
            LIFECYCLE_PUBLISHED_ID,
            Some("seed"),
        )?;
        let engine = self.create_term(
            &system.id,
            "Engine",
            "A complex mechanical device which converts energy into useful motion or physical effects.",
            LIFECYCLE_PUBLISHED_ID,
            Some("seed"),
        )?;
        let tire = self.create_term(
            &system.id,
            "Tire",
            "The rubber covering on a wheel.",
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

    /// The ready-made taxonomy hierarchy strategies, in the order they were
    /// added.
    pub fn list_strategy_choices(&self) -> Result<Vec<crate::models::StrategyChoice>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, sentence FROM strategy_choice ORDER BY position")?;
        let rows = stmt.query_map([], |row| {
            Ok(crate::models::StrategyChoice {
                id: row.get(0)?,
                name: row.get(1)?,
                sentence: row.get(2)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Add a ready-made strategy to the list. The name must be new.
    pub fn add_strategy_choice(
        &self,
        name: &str,
        sentence: &str,
    ) -> Result<crate::models::StrategyChoice> {
        needed("name", name, LIMIT_NAME)?;
        needed("taxonomy hierarchy strategy", sentence, LIMIT_STRATEGY)?;
        let id = Uuid::new_v4().to_string();
        let insert = self.conn.execute(
            "INSERT INTO strategy_choice (id, name, sentence, position)
             VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(position), -1) + 1 FROM strategy_choice))",
            params![id, name.trim(), sentence.trim()],
        );
        match insert {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(info, _))
                if info.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                return Err(ConexusError::Invalid(
                    "name",
                    "a strategy choice with this name is in the list already".into(),
                ));
            }
            Err(err) => return Err(err.into()),
        }
        Ok(crate::models::StrategyChoice {
            id,
            name: name.trim().to_string(),
            sentence: sentence.trim().to_string(),
        })
    }

    /// Change the name or the sentence of a ready-made strategy. A taxonomy
    /// that used the old sentence keeps the sentence it has.
    pub fn update_strategy_choice(
        &self,
        id: &str,
        name: &str,
        sentence: &str,
    ) -> Result<crate::models::StrategyChoice> {
        needed("name", name, LIMIT_NAME)?;
        needed("taxonomy hierarchy strategy", sentence, LIMIT_STRATEGY)?;
        let update = self.conn.execute(
            "UPDATE strategy_choice SET name = ?1, sentence = ?2 WHERE id = ?3",
            params![name.trim(), sentence.trim(), id],
        );
        match update {
            Ok(0) => Err(ConexusError::NotFound),
            Ok(_) => Ok(crate::models::StrategyChoice {
                id: id.to_string(),
                name: name.trim().to_string(),
                sentence: sentence.trim().to_string(),
            }),
            Err(rusqlite::Error::SqliteFailure(info, _))
                if info.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(ConexusError::Invalid(
                    "name",
                    "a strategy choice with this name is in the list already".into(),
                ))
            }
            Err(err) => Err(err.into()),
        }
    }

    /// Take a ready-made strategy off the list. A taxonomy that used its
    /// sentence keeps the sentence.
    pub fn delete_strategy_choice(&self, id: &str) -> Result<()> {
        let gone = self
            .conn
            .execute("DELETE FROM strategy_choice WHERE id = ?1", params![id])?;
        if gone == 0 {
            return Err(ConexusError::NotFound);
        }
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
        // A taxonomy needs a glossary and a strategy sentence. It has its own
        // function, `create_taxonomy`.
        if system_type == TYPE_TAXONOMY {
            return Err(ConexusError::Invalid(
                "type",
                "a taxonomy needs a glossary and a taxonomy hierarchy strategy".into(),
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
        if system_type == TYPE_GLOSSARY || system_type == TYPE_THESAURUS {
            self.set_glossary_connectors(&system.id, &[CONNECTOR_PERSONAL.to_string()])?;
        }
        Ok(system)
    }

    /// Make a taxonomy over the terms of a glossary.
    ///
    /// The strategy is one plain sentence that says the rule the terms are
    /// grouped by. The taxonomy starts with a flat tree: no term has a parent.
    /// One glossary can have many taxonomies.
    #[allow(clippy::too_many_arguments)]
    pub fn create_taxonomy(
        &self,
        name: &str,
        description: &str,
        glossary_id: &str,
        strategy: &str,
        lifecycle_status_id: &str,
        user_id: Option<&str>,
    ) -> Result<KnowledgeBasedSystem> {
        needed("name", name, LIMIT_NAME)?;
        optional("description", description, LIMIT_DESCRIPTION)?;
        needed("taxonomy hierarchy strategy", strategy, LIMIT_STRATEGY)?;
        let glossary = match self.get_system(glossary_id) {
            Ok(glossary) if glossary.system_type == TYPE_GLOSSARY => glossary,
            Ok(_) | Err(ConexusError::NotFound) => {
                return Err(ConexusError::Invalid(
                    "glossary_id",
                    "a taxonomy takes its terms from a glossary. This is not a glossary".into(),
                ))
            }
            Err(err) => return Err(err),
        };
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO knowledge_based_system
                (id, knowledge_based_system_name, description, type, supported_language,
                 lifecycle_status_id, glossary_id, taxonomy_hierarchy_strategy)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                name,
                description,
                TYPE_TAXONOMY,
                glossary.supported_language,
                lifecycle_status_id,
                glossary.id,
                strategy.trim()
            ],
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

    /// Change the sentence that says the rule a taxonomy groups its terms by.
    pub fn set_hierarchy_strategy(
        &self,
        id: &str,
        strategy: &str,
        user_id: Option<&str>,
    ) -> Result<KnowledgeBasedSystem> {
        let current = self.get_system(id)?;
        if current.system_type != TYPE_TAXONOMY {
            return Err(ConexusError::Invalid(
                "taxonomy_hierarchy_strategy",
                "only a taxonomy has a taxonomy hierarchy strategy".into(),
            ));
        }
        needed("taxonomy hierarchy strategy", strategy, LIMIT_STRATEGY)?;
        self.conn.execute(
            "UPDATE knowledge_based_system SET taxonomy_hierarchy_strategy = ?1 WHERE id = ?2",
            params![strategy.trim(), id],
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

    /// The taxonomies that take their terms from this glossary.
    pub fn taxonomies_of(&self, glossary_id: &str) -> Result<Vec<KnowledgeBasedSystem>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {SYSTEM_COLUMNS} FROM knowledge_based_system
             WHERE glossary_id = ?1 ORDER BY knowledge_based_system_name"
        ))?;
        let rows = stmt.query_map(params![glossary_id], system_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// The list that was asked for, and the list its terms live in. For a
    /// taxonomy the second one is its glossary. For every other type the two
    /// are the same list.
    fn home_of(&self, system_id: &str) -> Result<(KnowledgeBasedSystem, KnowledgeBasedSystem)> {
        let asked = self.require_holds_terms(system_id)?;
        if asked.system_type != TYPE_TAXONOMY {
            return Ok((asked.clone(), asked));
        }
        let Some(glossary_id) = asked.glossary_id.clone() else {
            return Err(ConexusError::NotGlossary);
        };
        let home = self.get_system(&glossary_id)?;
        Ok((asked, home))
    }

    /// The parent of each term in the tree of one taxonomy.
    fn tree_of(&self, taxonomy_id: &str) -> Result<std::collections::HashMap<String, String>> {
        let mut stmt = self.conn.prepare(
            "SELECT term_id, parent_id FROM taxonomy_parent
             WHERE taxonomy_id = ?1 AND parent_id IS NOT NULL",
        )?;
        let rows = stmt.query_map(params![taxonomy_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut out = std::collections::HashMap::new();
        for row in rows {
            let (term_id, parent_id): (String, String) = row?;
            out.insert(term_id, parent_id);
        }
        Ok(out)
    }

    /// Put a term below a parent in the tree of one taxonomy. No parent puts
    /// the term at the top.
    fn set_tree_parent(
        &self,
        taxonomy_id: &str,
        term_id: &str,
        parent_id: Option<&str>,
    ) -> Result<()> {
        match parent_id {
            Some(parent_id) => self.conn.execute(
                "INSERT INTO taxonomy_parent (taxonomy_id, term_id, parent_id)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT (taxonomy_id, term_id) DO UPDATE SET parent_id = excluded.parent_id",
                params![taxonomy_id, term_id, parent_id],
            )?,
            None => self.conn.execute(
                "DELETE FROM taxonomy_parent WHERE taxonomy_id = ?1 AND term_id = ?2",
                params![taxonomy_id, term_id],
            )?,
        };
        Ok(())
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
        self.update_system_details(
            id,
            name,
            description,
            long_description,
            language,
            lifecycle_status_id,
            None,
            None,
            None,
            None,
            None,
            user_id,
        )
    }

    /// Change the fields of a list, including origin, author, and source.
    /// Blank `author_id`, `source_url`, `source_publisher`, or
    /// `source_reference` clears that field.
    #[allow(clippy::too_many_arguments)]
    pub fn update_system_details(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
        long_description: Option<&str>,
        language: Option<&str>,
        lifecycle_status_id: Option<&str>,
        origin: Option<&str>,
        author_id: Option<&str>,
        source_url: Option<&str>,
        source_publisher: Option<&str>,
        source_reference: Option<&str>,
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
        let origin = match origin {
            Some(value) => check_origin(value)?.to_string(),
            None => current.origin.clone(),
        };
        let author_id = match author_id {
            Some(value) => {
                let value = filled(Some(value));
                if let Some(author_id) = value {
                    let _ = self.get_author(author_id)?;
                    Some(author_id.to_string())
                } else {
                    None
                }
            }
            None => current.author_id.clone(),
        };
        let source_url = match source_url {
            Some(value) => {
                optional("source url", value, LIMIT_SOURCE_URL)?;
                filled(Some(value)).map(str::to_string)
            }
            None => current.source_url.clone(),
        };
        let source_publisher = match source_publisher {
            Some(value) => {
                optional("source publisher", value, LIMIT_SOURCE_PUBLISHER)?;
                filled(Some(value)).map(str::to_string)
            }
            None => current.source_publisher.clone(),
        };
        let source_reference = match source_reference {
            Some(value) => {
                optional("source reference", value, LIMIT_SOURCE_REFERENCE)?;
                filled(Some(value)).map(str::to_string)
            }
            None => current.source_reference.clone(),
        };
        let name = name.unwrap_or(&current.knowledge_based_system_name);
        let description = description.unwrap_or(&current.description);
        let long_description = long_description.unwrap_or(&current.long_description);
        let language = language.unwrap_or(&current.supported_language);
        let lifecycle_status_id = lifecycle_status_id.unwrap_or(&current.lifecycle_status_id);
        self.conn.execute(
            "UPDATE knowledge_based_system
             SET knowledge_based_system_name = ?1, description = ?2, long_description = ?3,
                 supported_language = ?4, lifecycle_status_id = ?5, origin = ?6,
                 author_id = ?7, source_url = ?8, source_publisher = ?9, source_reference = ?10
             WHERE id = ?11",
            params![
                name,
                description,
                long_description,
                language,
                lifecycle_status_id,
                origin,
                author_id,
                source_url,
                source_publisher,
                source_reference,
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
        // A taxonomy cannot stand without its glossary.
        let taxonomies = self.taxonomies_of(id)?.len();
        if taxonomies > 0 {
            return Err(ConexusError::Invalid(
                "glossary",
                format!("{taxonomies} taxonomies use this glossary. Delete them first"),
            ));
        }
        self.conn.execute(
            "DELETE FROM taxonomy_parent WHERE taxonomy_id = ?1
                OR term_id IN (SELECT id FROM term WHERE system_id = ?1)",
            params![id],
        )?;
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
        // A term made through a taxonomy goes into the glossary of the
        // taxonomy. The parent, if one is sent, goes into the tree of the
        // taxonomy.
        let (asked, system) = self.home_of(system_id)?;
        let tree = asked.system_type == TYPE_TAXONOMY;
        let asked_id = system_id;
        let system_id = system.id.as_str();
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
            if asked.system_type == TYPE_GLOSSARY {
                return Err(no_tree_in_a_glossary());
            }
            self.check_parent(asked_id, None, parent_id)?;
        }
        // The row of the term holds a parent only where the tree is part of
        // the list itself.
        let row_parent = if tree { None } else { parent_id.clone() };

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
                row_parent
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
        if tree {
            self.set_tree_parent(asked_id, &id, parent_id.as_deref())?;
        }
        tx.commit()?;
        self.get_term(asked_id, &id)
    }

    /// One term of a list. Through a taxonomy, the term comes from the
    /// glossary and shows the parent it has in that taxonomy.
    pub fn get_term(&self, system_id: &str, term_id: &str) -> Result<Term> {
        let asked = self.get_system(system_id)?;
        let tree = asked.system_type == TYPE_TAXONOMY;
        let home = match (&asked.glossary_id, tree) {
            (Some(glossary_id), true) => glossary_id.as_str(),
            _ => system_id,
        };
        let row = self
            .conn
            .query_row(
                &format!("SELECT {TERM_COLUMNS} FROM term WHERE id = ?1 AND system_id = ?2"),
                params![term_id, home],
                term_from_row,
            )
            .optional()?;
        let mut term = row.ok_or(ConexusError::NotFound)?;
        if tree {
            term.parent_id = self
                .conn
                .query_row(
                    "SELECT parent_id FROM taxonomy_parent
                     WHERE taxonomy_id = ?1 AND term_id = ?2",
                    params![system_id, term_id],
                    |row| row.get(0),
                )
                .optional()?
                .flatten();
        }
        Ok(term)
    }

    pub fn get_term_by_word(&self, system_id: &str, word: &str) -> Result<Term> {
        let (_, home) = self.home_of(system_id)?;
        let id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM term WHERE system_id = ?1 AND word = ?2",
                params![home.id, word],
                |row| row.get(0),
            )
            .optional()?;
        self.get_term(system_id, &id.ok_or(ConexusError::NotFound)?)
    }

    /// The terms of a list. A taxonomy gives the terms of its glossary, each
    /// with the parent it has in that taxonomy.
    pub fn list_terms(&self, system_id: &str) -> Result<Vec<Term>> {
        let asked = self.get_system(system_id)?;
        let tree = asked.system_type == TYPE_TAXONOMY;
        let home = match (&asked.glossary_id, tree) {
            (Some(glossary_id), true) => glossary_id.clone(),
            _ => system_id.to_string(),
        };
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {TERM_COLUMNS} FROM term WHERE system_id = ?1 ORDER BY word"
        ))?;
        let rows = stmt.query_map(params![home], term_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        if tree {
            let parents = self.tree_of(system_id)?;
            for term in &mut out {
                term.parent_id = parents.get(&term.id).cloned();
            }
        }
        Ok(out)
    }

    /// Find a text in every list that is not archived. The search looks in
    /// the word, the other names and the definition of each term. Case does
    /// not matter. A taxonomy holds no terms of its own, so each term is
    /// found one time, in the glossary or the SKOS list that holds it.
    ///
    /// The best hits come first: the same word, then a word that starts with
    /// the text, then a word that has the text, then an other name, then a
    /// definition.
    pub fn search_terms(&self, text: &str) -> Result<Vec<SearchHit>> {
        let needle = text.trim().to_lowercase();
        if needle.is_empty() {
            return Err(ConexusError::Invalid("q", "type the text to find".into()));
        }
        let columns = TERM_COLUMNS
            .split(", ")
            .map(|column| format!("t.{}", column.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {columns}, s.knowledge_based_system_name, s.type
             FROM term t JOIN knowledge_based_system s ON s.id = t.system_id
             WHERE s.archived = 0"
        ))?;
        let rows = stmt.query_map([], |row| {
            Ok((term_from_row(row)?, row.get::<_, String>(9)?, row.get::<_, String>(10)?))
        })?;
        let mut ranked = Vec::new();
        for row in rows {
            let (term, list_name, list_type) = row?;
            let word = term.word.to_lowercase();
            let (rank, matched_in) = if word == needle {
                (0, "word")
            } else if word.starts_with(&needle) {
                (1, "word")
            } else if word.contains(&needle) {
                (2, "word")
            } else if term.alt_labels.iter().any(|name| name.to_lowercase().contains(&needle)) {
                (3, "alt_label")
            } else if term.definition.to_lowercase().contains(&needle) {
                (4, "definition")
            } else {
                continue;
            };
            ranked.push((
                rank,
                word,
                SearchHit {
                    term,
                    knowledge_based_system_name: list_name,
                    system_type: list_type,
                    matched_in: matched_in.into(),
                },
            ));
        }
        ranked.sort_by(|a, b| {
            (a.0, &a.1, &a.2.knowledge_based_system_name)
                .cmp(&(b.0, &b.1, &b.2.knowledge_based_system_name))
        });
        Ok(ranked.into_iter().map(|(_, _, hit)| hit).collect())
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
        // A change made through a taxonomy changes the term in the glossary.
        // Only the parent belongs to the taxonomy.
        let (asked, system) = self.home_of(system_id)?;
        let tree = asked.system_type == TYPE_TAXONOMY;
        let asked_id = system_id;
        let system_id = system.id.as_str();
        let current = self.get_term(asked_id, term_id)?;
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
                    if asked.system_type == TYPE_GLOSSARY {
                        return Err(no_tree_in_a_glossary());
                    }
                    self.check_parent(asked_id, Some(term_id), parent_id)?;
                }
                parent_id
            }
        };
        let row_parent = if tree { None } else { parent_id.clone() };
        // True when the caller sent something that changes the term itself.
        let term_changed = !tree
            || patch.word.is_some()
            || patch.definition.is_some()
            || patch.lifecycle_status_id.is_some()
            || patch.notation.is_some()
            || patch.alt_labels.is_some();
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
                row_parent,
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
        if term_changed {
            let term = self.get_term(system_id, term_id)?;
            self.record_version(
                &term.id,
                OBJECT_TERM,
                serde_json::to_string(&term)?,
                user_id,
            )?;
        }
        if tree && patch.parent_id.is_some() {
            self.set_tree_parent(asked_id, term_id, parent_id.as_deref())?;
        }
        tx.commit()?;
        self.get_term(asked_id, term_id)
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

    /// Delete a term. The terms below it move up to its parent, or to the top
    /// of the tree if it had none. On a SKOS list its concept id stays in the
    /// list of used ids, so no other term can ever take it.
    pub fn delete_term(
        &self,
        system_id: &str,
        term_id: &str,
        user_id: Option<&str>,
    ) -> Result<()> {
        let asked = self.require_holds_terms(system_id)?;
        if asked.system_type == TYPE_TAXONOMY {
            return Err(ConexusError::Invalid(
                "term",
                "a taxonomy takes its terms from a glossary. Delete the term in the glossary"
                    .into(),
            ));
        }
        let term = self.get_term(system_id, term_id)?;
        let tx = self.conn.unchecked_transaction()?;
        self.record_version(&term.id, OBJECT_TERM, serde_json::to_string(&term)?, user_id)?;
        // In each taxonomy over this list, the terms below the deleted term
        // move up to its parent there, or to the top.
        self.conn.execute(
            "UPDATE taxonomy_parent
             SET parent_id = (SELECT up.parent_id FROM taxonomy_parent up
                              WHERE up.taxonomy_id = taxonomy_parent.taxonomy_id
                                AND up.term_id = ?1)
             WHERE parent_id = ?1",
            params![term_id],
        )?;
        self.conn.execute(
            "DELETE FROM taxonomy_parent WHERE term_id = ?1 OR parent_id IS NULL",
            params![term_id],
        )?;
        self.conn.execute(
            "UPDATE term SET parent_id = ?1 WHERE system_id = ?2 AND parent_id = ?3",
            params![term.parent_id, system_id, term_id],
        )?;
        self.conn.execute(
            "DELETE FROM term WHERE id = ?1 AND system_id = ?2",
            params![term_id, system_id],
        )?;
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
                self.update_system_details(
                    &system.id,
                    Some(&system.knowledge_based_system_name),
                    Some(&system.description),
                    Some(&system.long_description),
                    Some(&system.supported_language),
                    Some(&system.lifecycle_status_id),
                    Some(&system.origin),
                    Some(system.author_id.as_deref().unwrap_or("")),
                    Some(system.source_url.as_deref().unwrap_or("")),
                    Some(system.source_publisher.as_deref().unwrap_or("")),
                    Some(system.source_reference.as_deref().unwrap_or("")),
                    user_id,
                )?;
            }
            OBJECT_AUTHOR => {
                let author: Author = serde_json::from_str(&state_json)?;
                match self.get_author(&author.id) {
                    Ok(_) => {
                        self.update_author(
                            &author.id,
                            Some(&author.name),
                            Some(&author.author_type),
                            Some(author.url.as_deref().unwrap_or("")),
                            Some(&author.notes),
                            user_id,
                        )?;
                    }
                    Err(ConexusError::NotFound) => {
                        self.conn.execute(
                            "INSERT INTO author (id, name, author_type, url, notes)
                             VALUES (?1, ?2, ?3, ?4, ?5)",
                            params![
                                author.id,
                                author.name,
                                author.author_type,
                                author.url,
                                author.notes
                            ],
                        )?;
                        self.record_version(
                            &author.id,
                            OBJECT_AUTHOR,
                            serde_json::to_string(&author)?,
                            user_id,
                        )?;
                    }
                    Err(err) => return Err(err),
                }
            }
            _ => return Err(ConexusError::UnknownObjectType),
        }
        Ok(())
    }

    /* ---------- authors ---------- */

    pub fn list_authors(&self) -> Result<Vec<Author>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, author_type, url, notes FROM author
             ORDER BY lower(name), id",
        )?;
        let rows = stmt.query_map([], author_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_author(&self, id: &str) -> Result<Author> {
        self.conn
            .query_row(
                "SELECT id, name, author_type, url, notes FROM author WHERE id = ?1",
                params![id],
                author_from_row,
            )
            .optional()?
            .ok_or(ConexusError::NotFound)
    }

    pub fn create_author(
        &self,
        name: &str,
        author_type: &str,
        url: Option<&str>,
        notes: &str,
        user_id: Option<&str>,
    ) -> Result<Author> {
        needed("name", name, LIMIT_AUTHOR_NAME)?;
        let author_type = check_author_type(author_type)?;
        if let Some(url) = url {
            optional("url", url, LIMIT_SOURCE_URL)?;
        }
        optional("notes", notes, LIMIT_AUTHOR_NOTES)?;
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO author (id, name, author_type, url, notes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                name.trim(),
                author_type,
                filled(url).map(str::to_string),
                notes.trim()
            ],
        )?;
        let author = self.get_author(&id)?;
        self.record_version(
            &author.id,
            OBJECT_AUTHOR,
            serde_json::to_string(&author)?,
            user_id,
        )?;
        Ok(author)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_author(
        &self,
        id: &str,
        name: Option<&str>,
        author_type: Option<&str>,
        url: Option<&str>,
        notes: Option<&str>,
        user_id: Option<&str>,
    ) -> Result<Author> {
        let current = self.get_author(id)?;
        if let Some(value) = name {
            needed("name", value, LIMIT_AUTHOR_NAME)?;
        }
        let author_type = match author_type {
            Some(value) => check_author_type(value)?.to_string(),
            None => current.author_type.clone(),
        };
        let url = match url {
            Some(value) => {
                optional("url", value, LIMIT_SOURCE_URL)?;
                filled(Some(value)).map(str::to_string)
            }
            None => current.url.clone(),
        };
        if let Some(value) = notes {
            optional("notes", value, LIMIT_AUTHOR_NOTES)?;
        }
        let name = name.unwrap_or(&current.name);
        let notes = notes.unwrap_or(&current.notes);
        self.conn.execute(
            "UPDATE author
             SET name = ?1, author_type = ?2, url = ?3, notes = ?4
             WHERE id = ?5",
            params![name.trim(), author_type, url, notes.trim(), id],
        )?;
        let author = self.get_author(id)?;
        self.record_version(
            &author.id,
            OBJECT_AUTHOR,
            serde_json::to_string(&author)?,
            user_id,
        )?;
        Ok(author)
    }

    pub fn delete_author(&self, id: &str) -> Result<()> {
        let _ = self.get_author(id)?;
        // Lists that pointed at this author keep their other fields and lose
        // only the link.
        self.conn.execute(
            "UPDATE knowledge_based_system SET author_id = NULL WHERE author_id = ?1",
            params![id],
        )?;
        self.conn
            .execute("DELETE FROM author WHERE id = ?1", params![id])?;
        Ok(())
    }

    /* ---------- dictionary connectors and stored entries ---------- */

    /// Which dictionary connectors a glossary (or thesaurus / SKOS list) uses.
    pub fn list_glossary_connectors(&self, system_id: &str) -> Result<Vec<String>> {
        let system = self.require_holds_terms(system_id)?;
        if system.system_type == TYPE_TAXONOMY {
            return Err(ConexusError::Invalid(
                "system",
                "a taxonomy takes its definitions from its glossary. Set connectors on the glossary"
                    .into(),
            ));
        }
        let mut stmt = self.conn.prepare(
            "SELECT connector_id FROM glossary_connector
             WHERE system_id = ?1
             ORDER BY connector_id",
        )?;
        let rows = stmt.query_map(params![system_id], |row| row.get(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Replace the connector list for a glossary. Every id must be a known
    /// connector. An empty list is refused: a glossary always has at least
    /// the personal connector.
    pub fn set_glossary_connectors(
        &self,
        system_id: &str,
        connector_ids: &[String],
    ) -> Result<Vec<String>> {
        let system = self.require_holds_terms(system_id)?;
        if system.system_type == TYPE_TAXONOMY {
            return Err(ConexusError::Invalid(
                "system",
                "a taxonomy takes its definitions from its glossary. Set connectors on the glossary"
                    .into(),
            ));
        }
        if connector_ids.is_empty() {
            return Err(ConexusError::Blank("connectors"));
        }
        let mut cleaned = Vec::new();
        for id in connector_ids {
            let id = id.trim();
            if id.is_empty() {
                return Err(ConexusError::Blank("connector"));
            }
            let Some(info) = connector_by_id(id) else {
                return Err(ConexusError::Invalid(
                    "connector",
                    format!("unknown connector `{id}`"),
                ));
            };
            if !info.available {
                return Err(ConexusError::Invalid(
                    "connector",
                    format!("connector `{id}` is not available yet"),
                ));
            }
            if !cleaned.iter().any(|kept: &String| kept == id) {
                cleaned.push(id.to_string());
            }
        }
        let tx = self.conn.unchecked_transaction()?;
        self.conn.execute(
            "DELETE FROM glossary_connector WHERE system_id = ?1",
            params![system_id],
        )?;
        for id in &cleaned {
            self.conn.execute(
                "INSERT INTO glossary_connector (system_id, connector_id) VALUES (?1, ?2)",
                params![system_id, id],
            )?;
        }
        tx.commit()?;
        Ok(cleaned)
    }

    /// Look up stored dictionary entries for a word on one list. With no word,
    /// every stored entry on the list is returned.
    pub fn list_dictionary_entries(
        &self,
        system_id: &str,
        word: Option<&str>,
    ) -> Result<Vec<StoredDictionaryEntry>> {
        let _ = self.require_holds_terms(system_id)?;
        let word_key = word.map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty());
        let sql = if word_key.is_some() {
            "SELECT id, system_id, connector_id, word, sense_id, part_of_speech, ordinal,
                    definition, source_json, term_id
             FROM dictionary_entry
             WHERE system_id = ?1 AND word_key = ?2
             ORDER BY connector_id, ordinal"
        } else {
            "SELECT id, system_id, connector_id, word, sense_id, part_of_speech, ordinal,
                    definition, source_json, term_id
             FROM dictionary_entry
             WHERE system_id = ?1
             ORDER BY word_key, connector_id, ordinal"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let mapped = match word_key {
            Some(key) => stmt.query_map(params![system_id, key], stored_entry_from_row)?,
            None => stmt.query_map(params![system_id], stored_entry_from_row)?,
        };
        let mut out = Vec::new();
        for row in mapped {
            out.push(row?);
        }
        Ok(out)
    }

    /// Store one dictionary entry for a list. Replaces an existing row with
    /// the same connector, word and sense id.
    pub fn upsert_dictionary_entry(
        &self,
        system_id: &str,
        connector_id: &str,
        entry: &DictionaryEntry,
        term_id: Option<&str>,
    ) -> Result<StoredDictionaryEntry> {
        let _ = self.require_holds_terms(system_id)?;
        let info = connector_by_id(connector_id).ok_or_else(|| {
            ConexusError::Invalid(
                "connector",
                format!("unknown connector `{connector_id}`"),
            )
        })?;
        if !info.available {
            return Err(ConexusError::Invalid(
                "connector",
                format!("connector `{connector_id}` is not available yet"),
            ));
        }
        needed("word", &entry.word, LIMIT_WORD)?;
        needed("definition", &entry.definition, LIMIT_DEFINITION)?;
        if entry.sense.id.trim().is_empty() {
            return Err(ConexusError::Blank("sense id"));
        }
        if let Some(term_id) = term_id {
            let _ = self.get_term(system_id, term_id)?;
        }
        let word_key = entry.word.trim().to_lowercase();
        let source_json = serde_json::to_string(&entry.source)?;
        let existing: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM dictionary_entry
                 WHERE system_id = ?1 AND connector_id = ?2 AND word_key = ?3 AND sense_id = ?4",
                params![system_id, connector_id, word_key, entry.sense.id],
                |row| row.get(0),
            )
            .optional()?;
        let id = existing.unwrap_or_else(|| Uuid::new_v4().to_string());
        self.conn.execute(
            "INSERT INTO dictionary_entry
                (id, system_id, connector_id, word, word_key, sense_id, part_of_speech, ordinal,
                 definition, source_json, term_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (system_id, connector_id, word_key, sense_id) DO UPDATE SET
                word = excluded.word,
                part_of_speech = excluded.part_of_speech,
                ordinal = excluded.ordinal,
                definition = excluded.definition,
                source_json = excluded.source_json,
                term_id = COALESCE(excluded.term_id, dictionary_entry.term_id)",
            params![
                id,
                system_id,
                connector_id,
                entry.word.trim(),
                word_key,
                entry.sense.id,
                entry.sense.part_of_speech,
                entry.sense.ordinal as i64,
                entry.definition.trim(),
                source_json,
                term_id
            ],
        )?;
        let linked: Option<String> = self
            .conn
            .query_row(
                "SELECT term_id FROM dictionary_entry WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        Ok(StoredDictionaryEntry {
            id,
            system_id: system_id.to_string(),
            connector_id: connector_id.to_string(),
            entry: entry.clone(),
            term_id: linked,
        })
    }

    /// Look up a word through a connector. For `personal`, answers come from
    /// the stored entries on this list. For external connectors, the live
    /// adapter is called.
    pub fn lookup_dictionary(
        &self,
        system_id: Option<&str>,
        connector_id: &str,
        word: &str,
        language: &str,
    ) -> Result<Vec<DictionaryEntry>> {
        let info = connector_by_id(connector_id).ok_or_else(|| {
            ConexusError::Invalid(
                "connector",
                format!("unknown connector `{connector_id}`"),
            )
        })?;
        if !info.available {
            return Err(ConexusError::Invalid(
                "connector",
                format!("connector `{connector_id}` is not available yet"),
            ));
        }
        if connector_id == CONNECTOR_PERSONAL {
            let system_id = system_id.ok_or_else(|| {
                ConexusError::Invalid(
                    "system",
                    "a personal lookup needs a glossary so it knows which definitions to read"
                        .into(),
                )
            })?;
            let stored = self.list_dictionary_entries(system_id, Some(word))?;
            return Ok(stored
                .into_iter()
                .filter(|row| row.connector_id == CONNECTOR_PERSONAL)
                .map(|row| row.entry)
                .collect());
        }
        let connector = crate::dictionary::open_connector(connector_id)?;
        connector.lookup(word, language)
    }

    /// Import one dictionary entry into a glossary as a term, and keep the
    /// source reference beside it. A new word becomes a draft. An existing
    /// word gets its definition updated.
    pub fn import_dictionary_entry(
        &self,
        system_id: &str,
        connector_id: &str,
        entry: &DictionaryEntry,
        user_id: Option<&str>,
    ) -> Result<(Term, StoredDictionaryEntry)> {
        let _ = self.require_holds_terms(system_id)?;
        needed("word", &entry.word, LIMIT_WORD)?;
        needed("definition", &entry.definition, LIMIT_DEFINITION)?;

        // Remember this connector on the list when the person imports from it.
        let mut connectors = self.list_glossary_connectors(system_id)?;
        if !connectors.iter().any(|id| id == connector_id) {
            connectors.push(connector_id.to_string());
            self.set_glossary_connectors(system_id, &connectors)?;
        }

        let term = match self.get_term_by_word(system_id, entry.word.trim()) {
            Ok(existing) => self.update_term(
                system_id,
                &existing.id,
                None,
                Some(entry.definition.trim()),
                None,
                user_id,
            )?,
            Err(ConexusError::NotFound) => self.create_term(
                system_id,
                entry.word.trim(),
                entry.definition.trim(),
                LIFECYCLE_DRAFT_ID,
                user_id,
            )?,
            Err(err) => return Err(err),
        };
        let stored =
            self.upsert_dictionary_entry(system_id, connector_id, entry, Some(&term.id))?;
        Ok((term, stored))
    }

    /// Add or replace a personal definition on a list and import it as a term.
    pub fn add_personal_definition(
        &self,
        system_id: &str,
        word: &str,
        definition: &str,
        part_of_speech: Option<&str>,
        ordinal: u32,
        user_id: Option<&str>,
    ) -> Result<(Term, StoredDictionaryEntry)> {
        let personal = crate::dictionary::PersonalConnector::new();
        let entry = personal.upsert(word, definition, part_of_speech, ordinal, user_id)?;
        self.import_dictionary_entry(system_id, CONNECTOR_PERSONAL, &entry, user_id)
    }
}

fn stored_entry_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredDictionaryEntry> {
    let source_json: String = row.get(8)?;
    let source: SourceReference = serde_json::from_str(&source_json).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, Box::new(err))
    })?;
    Ok(StoredDictionaryEntry {
        id: row.get(0)?,
        system_id: row.get(1)?,
        connector_id: row.get(2)?,
        entry: DictionaryEntry::new(
            row.get::<_, String>(3)?,
            crate::dictionary::Sense {
                id: row.get(4)?,
                part_of_speech: row.get(5)?,
                ordinal: row.get::<_, i64>(6)? as u32,
            },
            row.get::<_, String>(7)?,
            source,
        ),
        term_id: row.get(9)?,
    })
}
