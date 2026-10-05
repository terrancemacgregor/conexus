use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::error::{ConexusError, Result};
use crate::models::{
    Concept, KnowledgeBasedSystem, LifecycleStatus, Term, TestData, OBJECT_CONCEPT,
    TYPE_CONCEPT_SCHEME, LIFECYCLE_DEPRECATION,
    LIFECYCLE_DEPRECATION_ID, LIFECYCLE_DRAFT, LIFECYCLE_DRAFT_ID, LIFECYCLE_PUBLISHED,
    LIFECYCLE_PUBLISHED_ID, LIMIT_DEFINITION, LIMIT_DESCRIPTION, LIMIT_LANGUAGE,
    LIMIT_LONG_DESCRIPTION, LIMIT_NAME, LIMIT_WORD, OBJECT_KNOWLEDGE_BASED_SYSTEM, OBJECT_TERM,
    TYPE_TERMS_LIST,
};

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

const MIGRATION_006: &str = r#"
ALTER TABLE knowledge_based_system ADD COLUMN levels TEXT NOT NULL DEFAULT '[]';

CREATE TABLE concept (
    id TEXT PRIMARY KEY,
    system_id TEXT NOT NULL REFERENCES knowledge_based_system(id) ON DELETE CASCADE,
    pref_label TEXT NOT NULL,
    definition TEXT NOT NULL DEFAULT '',
    broader_id TEXT REFERENCES concept(id),
    lifecycle_status_id TEXT NOT NULL REFERENCES lifecycle_status(id),
    UNIQUE (system_id, pref_label)
);

CREATE INDEX concept_broader ON concept(broader_id);

CREATE TABLE concept_alt_label (
    concept_id TEXT NOT NULL REFERENCES concept(id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (concept_id, label)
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

/// The level names are kept as a JSON list in one column. A value that cannot be
/// read is treated as no levels rather than failing every read of the system.
fn levels_from(raw: String) -> Vec<String> {
    serde_json::from_str(&raw).unwrap_or_default()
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
            // The second knowledge type: a concept scheme, after SKOS. Only new
            // tables and one new column, so nothing already stored changes.
            self.conn.execute_batch(MIGRATION_006)?;
            self.conn
                .execute("INSERT INTO schema_migrations (version) VALUES (6)", [])?;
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
        self.conn.execute("DELETE FROM concept", [])?;
        self.conn.execute("DELETE FROM knowledge_based_system", [])?;
        self.conn.execute("DELETE FROM lifecycle_status", [])?;
        Ok(())
    }

    pub fn seed_test_data(&self) -> Result<TestData> {
        self.seed_lookups()?;
        let system = self.create_system(
            "Test terms",
            "The words a car workshop agreed on, used to try Conexus out.",
            TYPE_TERMS_LIST,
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
        self.conn.execute("DELETE FROM concept", [])?;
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
                "SELECT id, knowledge_based_system_name, description, long_description,
                        type, supported_language, lifecycle_status_id, levels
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
                        levels: levels_from(row.get(7)?),
                    })
                },
            )
            .optional()?;
        row.ok_or(ConexusError::NotFound)
    }

    pub fn list_systems(&self) -> Result<Vec<KnowledgeBasedSystem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, knowledge_based_system_name, description, long_description,
                    type, supported_language, lifecycle_status_id, levels
             FROM knowledge_based_system
             ORDER BY knowledge_based_system_name",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(KnowledgeBasedSystem {
                id: row.get(0)?,
                knowledge_based_system_name: row.get(1)?,
                description: row.get(2)?,
                long_description: row.get(3)?,
                system_type: row.get(4)?,
                supported_language: row.get(5)?,
                lifecycle_status_id: row.get(6)?,
                levels: levels_from(row.get(7)?),
            })
        })?;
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

    pub fn delete_system(&self, id: &str) -> Result<()> {
        self.get_system(id)?;
        self.conn.execute(
            "DELETE FROM version
             WHERE object_id = ?1
                OR object_id IN (SELECT id FROM term WHERE system_id = ?1)
                OR object_id IN (SELECT id FROM concept WHERE system_id = ?1)",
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

    fn require_terms_list(&self, system_id: &str) -> Result<KnowledgeBasedSystem> {
        let system = self.get_system(system_id)?;
        if system.system_type != TYPE_TERMS_LIST {
            return Err(ConexusError::NotTermsList);
        }
        Ok(system)
    }

    pub fn create_term(
        &self,
        system_id: &str,
        word: &str,
        definition: &str,
        lifecycle_status_id: &str,
        user_id: Option<&str>,
    ) -> Result<Term> {
        self.require_terms_list(system_id)?;
        needed("word", word, LIMIT_WORD)?;
        needed("definition", definition, LIMIT_DEFINITION)?;
        let id = Uuid::new_v4().to_string();
        let insert = self.conn.execute(
            "INSERT INTO term (id, system_id, word, definition, lifecycle_status_id)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, system_id, word, definition, lifecycle_status_id],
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
        let term = self.get_term(system_id, &id)?;
        self.record_version(&term.id, OBJECT_TERM, serde_json::to_string(&term)?, user_id)?;
        Ok(term)
    }

    pub fn get_term(&self, system_id: &str, term_id: &str) -> Result<Term> {
        let row = self
            .conn
            .query_row(
                "SELECT id, system_id, word, definition, lifecycle_status_id
                 FROM term WHERE id = ?1 AND system_id = ?2",
                params![term_id, system_id],
                |row| {
                    Ok(Term {
                        id: row.get(0)?,
                        system_id: row.get(1)?,
                        word: row.get(2)?,
                        definition: row.get(3)?,
                        lifecycle_status_id: row.get(4)?,
                    })
                },
            )
            .optional()?;
        row.ok_or(ConexusError::NotFound)
    }

    pub fn get_term_by_word(&self, system_id: &str, word: &str) -> Result<Term> {
        self.require_terms_list(system_id)?;
        let row = self
            .conn
            .query_row(
                "SELECT id, system_id, word, definition, lifecycle_status_id
                 FROM term WHERE system_id = ?1 AND word = ?2",
                params![system_id, word],
                |row| {
                    Ok(Term {
                        id: row.get(0)?,
                        system_id: row.get(1)?,
                        word: row.get(2)?,
                        definition: row.get(3)?,
                        lifecycle_status_id: row.get(4)?,
                    })
                },
            )
            .optional()?;
        row.ok_or(ConexusError::NotFound)
    }

    pub fn list_terms(&self, system_id: &str) -> Result<Vec<Term>> {
        self.get_system(system_id)?;
        let mut stmt = self.conn.prepare(
            "SELECT id, system_id, word, definition, lifecycle_status_id
             FROM term WHERE system_id = ?1 ORDER BY word",
        )?;
        let rows = stmt.query_map(params![system_id], |row| {
            Ok(Term {
                id: row.get(0)?,
                system_id: row.get(1)?,
                word: row.get(2)?,
                definition: row.get(3)?,
                lifecycle_status_id: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn update_term(
        &self,
        system_id: &str,
        term_id: &str,
        word: Option<&str>,
        definition: Option<&str>,
        lifecycle_status_id: Option<&str>,
        user_id: Option<&str>,
    ) -> Result<Term> {
        self.require_terms_list(system_id)?;
        let current = self.get_term(system_id, term_id)?;
        if let Some(value) = word {
            needed("word", value, LIMIT_WORD)?;
        }
        if let Some(value) = definition {
            needed("definition", value, LIMIT_DEFINITION)?;
        }
        let word = word.unwrap_or(&current.word);
        let definition = definition.unwrap_or(&current.definition);
        let lifecycle_status_id = lifecycle_status_id.unwrap_or(&current.lifecycle_status_id);
        let update = self.conn.execute(
            "UPDATE term SET word = ?1, definition = ?2, lifecycle_status_id = ?3
             WHERE id = ?4 AND system_id = ?5",
            params![word, definition, lifecycle_status_id, term_id, system_id],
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
        Ok(term)
    }

    pub fn delete_term(
        &self,
        system_id: &str,
        term_id: &str,
        user_id: Option<&str>,
    ) -> Result<()> {
        self.require_terms_list(system_id)?;
        let term = self.get_term(system_id, term_id)?;
        self.record_version(&term.id, OBJECT_TERM, serde_json::to_string(&term)?, user_id)?;
        self.conn.execute(
            "DELETE FROM term WHERE id = ?1 AND system_id = ?2",
            params![term_id, system_id],
        )?;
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
                self.require_terms_list(&term.system_id)?;
                match self.get_term(&term.system_id, &term.id) {
                    Ok(_) => {
                        self.update_term(
                            &term.system_id,
                            &term.id,
                            Some(&term.word),
                            Some(&term.definition),
                            Some(&term.lifecycle_status_id),
                            user_id,
                        )?;
                    }
                    Err(ConexusError::NotFound) => {
                        self.conn.execute(
                            "INSERT INTO term (id, system_id, word, definition, lifecycle_status_id)
                             VALUES (?1, ?2, ?3, ?4, ?5)",
                            params![
                                term.id,
                                term.system_id,
                                term.word,
                                term.definition,
                                term.lifecycle_status_id
                            ],
                        )?;
                        self.record_version(
                            &term.id,
                            OBJECT_TERM,
                            serde_json::to_string(&term)?,
                            user_id,
                        )?;
                    }
                    Err(err) => return Err(err),
                }
            }
            OBJECT_CONCEPT => {
                let concept: Concept = serde_json::from_str(&state_json)?;
                self.restore_concept(concept, user_id)?;
            }
            OBJECT_KNOWLEDGE_BASED_SYSTEM => {
                let system: KnowledgeBasedSystem = serde_json::from_str(&state_json)?;
                // Levels first, without a version of their own, so the one
                // version update_system writes holds the whole restored state.
                if self.get_system(&system.id)?.system_type == TYPE_CONCEPT_SCHEME {
                    self.write_levels(&system.id, &system.levels)?;
                }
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
