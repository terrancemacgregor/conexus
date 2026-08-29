use serde::{Deserialize, Serialize};

pub const TYPE_TERMS_LIST: &str = "terms-list";

pub const OBJECT_KNOWLEDGE_BASED_SYSTEM: &str = "knowledge-based-system";
pub const OBJECT_TERM: &str = "term";

pub const LIFECYCLE_DRAFT_ID: &str = "00000000-0000-4000-8000-000000000001";
pub const LIFECYCLE_PUBLISHED_ID: &str = "00000000-0000-4000-8000-000000000002";
pub const LIFECYCLE_DEPRECATION_ID: &str = "00000000-0000-4000-8000-000000000003";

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
