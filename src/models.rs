use serde::{Deserialize, Serialize};

pub const TYPE_TERMS_LIST: &str = "terms-list";
/// A tree of ideas, after W3C SKOS. Each concept has one preferred label and at
/// most one broader concept above it.
pub const TYPE_CONCEPT_SCHEME: &str = "concept-scheme";

pub const OBJECT_KNOWLEDGE_BASED_SYSTEM: &str = "knowledge-based-system";
pub const OBJECT_TERM: &str = "term";
pub const OBJECT_CONCEPT: &str = "concept";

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
/// One label on a concept, preferred or alternative. The same size as a word on
/// a terms list, because it does the same job.
pub const LIMIT_LABEL: usize = 120;
/// How many alternative labels one concept may carry. A concept with more than
/// this many other names is usually two concepts.
pub const LIMIT_ALT_LABELS: usize = 20;
/// How many named levels one concept scheme may have, and so how deep its tree
/// may go once levels are set.
pub const LIMIT_LEVELS: usize = 6;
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
    /// The names of the levels of a concept scheme, top first, such as
    /// Component, Feature, Subfeature. Empty for a terms list, and for a scheme
    /// with no depth limit. Versions written before this field existed read
    /// back as empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    pub id: String,
    pub system_id: String,
    pub word: String,
    pub definition: String,
    pub lifecycle_status_id: String,
}

/// One idea in a concept scheme. The idea is not the same as the word: the
/// preferred label is the official word for it, and the alternative labels are
/// the other words people use for the same idea.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Concept {
    pub id: String,
    pub system_id: String,
    pub pref_label: String,
    #[serde(default)]
    pub alt_labels: Vec<String>,
    /// What this project means by the concept. May be empty.
    #[serde(default)]
    pub definition: String,
    /// The concept this one sits under. `None` for a top concept.
    pub broader_id: Option<String>,
    pub lifecycle_status_id: String,
}

/// What to change on a concept. Every field left as `None` stays as it is.
/// `broader_id` has two layers: `None` leaves the parent alone, `Some(None)`
/// makes the concept a top concept, and `Some(Some(id))` moves it under `id`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConceptChange {
    pub pref_label: Option<String>,
    pub alt_labels: Option<Vec<String>>,
    pub definition: Option<String>,
    pub broader_id: Option<Option<String>>,
    pub lifecycle_status_id: Option<String>,
}

/// One concept with everything under it, for drawing a tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConceptNode {
    #[serde(flatten)]
    pub concept: Concept,
    /// 1 for a top concept, 2 for a concept under it, and so on.
    pub depth: usize,
    /// The name of the level at this depth, when the scheme names its levels.
    pub level: Option<String>,
    pub narrower: Vec<ConceptNode>,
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
