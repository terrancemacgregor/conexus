use serde::{Deserialize, Serialize};

pub const TYPE_TERMS_LIST: &str = "terms-list";

pub const OBJECT_KNOWLEDGE_BASED_SYSTEM: &str = "knowledge-based-system";
pub const OBJECT_TERM: &str = "term";

pub const LIFECYCLE_DRAFT_ID: &str = "00000000-0000-4000-8000-000000000001";
pub const LIFECYCLE_PUBLISHED_ID: &str = "00000000-0000-4000-8000-000000000002";
pub const LIFECYCLE_DEPRECATION_ID: &str = "00000000-0000-4000-8000-000000000003";

/// How much text each field will take, counted in characters. The server is
/// the one place these are set: it refuses anything longer, and the editor asks
/// for them at start up so a browser stops you before you get that far. They
/// are generous on purpose. The point is to keep one pasted page from breaking
/// a screen or filling a database, not to cramp anybody's writing.
pub const LIMIT_NAME: usize = 120;
/// The short description: what a knowledge system is for, in a line or two.
/// Short on purpose, because it stands in for the system wherever there is no
/// room for the detailed one.
pub const LIMIT_DESCRIPTION: usize = 240;
/// The detailed description has a page of its own, so it can run as long as
/// anybody wants to write. This number is a backstop against a runaway paste,
/// not a writing limit: it is about 40 pages of prose.
pub const LIMIT_LONG_DESCRIPTION: usize = 100_000;
pub const LIMIT_LANGUAGE: usize = 32;
pub const LIMIT_WORD: usize = 120;
pub const LIMIT_DEFINITION: usize = 4000;
pub const LIMIT_USER: usize = 120;
/// How much of a document the extract tool will read at once. About 100 pages.
/// A bigger file is refused before any of it is sent to a model, so nobody pays
/// for a mistake and no giant paste sits in memory.
pub const LIMIT_DOCUMENT: usize = 400_000;
/// A web address for a model service, and the name of a model on it.
pub const LIMIT_BASE_URL: usize = 400;
pub const LIMIT_MODEL: usize = 120;
pub const LIMIT_API_KEY: usize = 400;

pub const LIFECYCLE_DRAFT: &str = "draft";
pub const LIFECYCLE_PUBLISHED: &str = "published";
pub const LIFECYCLE_DEPRECATION: &str = "deprecation";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifecycleStatus {
    pub id: String,
    pub lifecycle_status_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeBasedSystem {
    pub id: String,
    pub knowledge_based_system_name: String,
    /// The short description: what this set of words is for. May be empty.
    /// Versions written before this field existed have no description, so it
    /// reads back as empty rather than failing.
    #[serde(default)]
    pub description: String,
    /// The detailed description: who agreed these words, how they are meant to
    /// be used, and anything else a reader needs. May be empty, and may be long.
    #[serde(default)]
    pub long_description: String,
    #[serde(rename = "type")]
    pub system_type: String,
    pub supported_language: String,
    pub lifecycle_status_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    pub id: String,
    pub system_id: String,
    pub word: String,
    pub definition: String,
    pub lifecycle_status_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionRow {
    pub id: String,
    pub object_id: String,
    pub object_type: String,
    pub version_number: i64,
    pub changed_at: String,
    pub state_json: String,
    pub user_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestData {
    pub system_id: String,
    pub car_id: String,
    pub engine_id: String,
    pub tire_id: String,
}
