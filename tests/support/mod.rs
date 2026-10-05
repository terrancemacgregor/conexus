//! Two ways to call Conexus, behind one set of verbs.
//!
//! A scenario is written once and run twice: once against the library in
//! process, once against the REST API. Both drivers take the same arguments and
//! hand back the same JSON, so a scenario cannot tell which one it is talking
//! to. If the two surfaces ever drift apart, the same scenario passes on one
//! driver and fails on the other, which names the drift on the spot.
//!
//! There are no assertions in this file. It is plumbing. See
//! `docs/testing/testing.md`.

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use conexus::http::{router, AppState};
use conexus::{ConceptChange, Conexus, ConexusError};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

/// What went wrong, in words both drivers can agree on.
#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    /// No such system, term, version, or report.
    NotFound,
    /// The request made sense but the store will not take it: a word that is
    /// already there, or items on a system that does not hold items.
    Conflict,
    /// The caller sent something the server will not hold: blank, or too long.
    Refused,
    Other(String),
}

pub type Answer = Result<Value, Fault>;

fn from_error(error: ConexusError) -> Fault {
    match error {
        ConexusError::NotFound => Fault::NotFound,
        ConexusError::NotTermsList
        | ConexusError::DuplicateWord
        | ConexusError::NotConceptScheme
        | ConexusError::DuplicateLabel
        | ConexusError::LabelClash
        | ConexusError::Loop
        | ConexusError::TooDeep
        | ConexusError::HasNarrower => Fault::Conflict,
        ConexusError::Blank(_)
        | ConexusError::TooLong(_, _)
        | ConexusError::TooMany(_, _)
        | ConexusError::Invalid(_, _) => Fault::Refused,
        other => Fault::Other(other.to_string()),
    }
}

fn from_status(status: StatusCode, body: &str) -> Fault {
    match status {
        StatusCode::NOT_FOUND => Fault::NotFound,
        StatusCode::CONFLICT => Fault::Conflict,
        StatusCode::BAD_REQUEST => Fault::Refused,
        _ => Fault::Other(format!("{status}: {body}")),
    }
}

/// A field a caller left out. The library takes `Option`, and REST leaves the
/// key out of the body, which is the same thing said two ways.
fn pick<'a>(patch: &'a Value, key: &str) -> Option<&'a str> {
    patch.get(key).and_then(|value| value.as_str())
}

pub enum Api {
    Library {
        db: Conexus,
        user: String,
        _dir: tempfile::TempDir,
    },
    Rest {
        app: Router,
        user: String,
        _dir: tempfile::TempDir,
    },
}

impl Api {
    pub fn library(user: &str) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let db = Conexus::open_path(dir.path().join("conexus.sqlite")).expect("open");
        db.seed_lookups().expect("lookups");
        Api::Library {
            db,
            user: user.to_string(),
            _dir: dir,
        }
    }

    pub fn rest(user: &str) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let db = Conexus::open_path(dir.path().join("conexus.sqlite")).expect("open");
        db.seed_lookups().expect("lookups");
        let app = router(AppState {
            db: Arc::new(Mutex::new(db)),
            project_name: "Test".into(),
        });
        Api::Rest {
            app,
            user: user.to_string(),
            _dir: dir,
        }
    }

    /// Which driver this is, for a failure message that says where it broke.
    pub fn name(&self) -> &'static str {
        match self {
            Api::Library { .. } => "library",
            Api::Rest { .. } => "rest",
        }
    }

    fn user(&self) -> &str {
        match self {
            Api::Library { user, .. } | Api::Rest { user, .. } => user,
        }
    }

    /* ---------- talking to the REST driver ---------- */

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<String, Fault> {
        let Api::Rest { app, .. } = self else {
            unreachable!("call is for the rest driver")
        };
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("x-conexus-user", self.user());
        let body = match body {
            Some(value) => {
                request = request.header("content-type", "application/json");
                Body::from(value.to_string())
            }
            None => Body::empty(),
        };
        let response = app
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .expect("router");
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8(bytes.to_vec()).unwrap_or_default();
        if status.is_success() {
            Ok(text)
        } else {
            Err(from_status(status, &text))
        }
    }

    async fn json(&self, method: &str, path: &str, body: Option<Value>) -> Answer {
        let text = self.call(method, path, body).await?;
        if text.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text).map_err(|error| Fault::Other(error.to_string()))
    }

    /* ---------- knowledge systems ---------- */

    pub async fn make_system(&self, name: &str, description: &str, kind: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .create_system(
                    name,
                    description,
                    kind,
                    "en",
                    conexus::LIFECYCLE_DRAFT_ID,
                    Some(self.user()),
                )
                .map(|system| serde_json::to_value(system).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "POST",
                    "/v1/knowledge-based-systems",
                    Some(json!({ "name": name, "description": description, "type": kind })),
                )
                .await
            }
        }
    }

    pub async fn systems(&self) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .list_systems()
                .map(|rows| serde_json::to_value(rows).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => self.json("GET", "/v1/knowledge-based-systems", None).await,
        }
    }

    pub async fn system(&self, id: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .get_system(id)
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json("GET", &format!("/v1/knowledge-based-systems/{id}"), None)
                    .await
            }
        }
    }

    pub async fn change_system(&self, id: &str, patch: Value) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .update_system(
                    id,
                    pick(&patch, "name"),
                    pick(&patch, "description"),
                    pick(&patch, "long_description"),
                    pick(&patch, "supported_language"),
                    pick(&patch, "lifecycle_status_id"),
                    Some(self.user()),
                )
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "PATCH",
                    &format!("/v1/knowledge-based-systems/{id}"),
                    Some(patch),
                )
                .await
            }
        }
    }

    pub async fn drop_system(&self, id: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .delete_system(id)
                .map(|_| Value::Null)
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json("DELETE", &format!("/v1/knowledge-based-systems/{id}"), None)
                    .await
            }
        }
    }

    /* ---------- terms ---------- */

    pub async fn add_term(&self, system: &str, word: &str, definition: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .create_term(
                    system,
                    word,
                    definition,
                    conexus::LIFECYCLE_DRAFT_ID,
                    Some(self.user()),
                )
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "POST",
                    &format!("/v1/knowledge-based-systems/{system}/items"),
                    Some(json!({ "word": word, "definition": definition })),
                )
                .await
            }
        }
    }

    pub async fn terms(&self, system: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .list_terms(system)
                .map(|rows| serde_json::to_value(rows).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "GET",
                    &format!("/v1/knowledge-based-systems/{system}/items"),
                    None,
                )
                .await
            }
        }
    }

    pub async fn term_by_word(&self, system: &str, word: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .get_term_by_word(system, word)
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                // The list route with ?word= is the lookup, and it answers with
                // a list of one so the shape never changes.
                let rows = self
                    .json(
                        "GET",
                        &format!("/v1/knowledge-based-systems/{system}/items?word={word}"),
                        None,
                    )
                    .await?;
                Ok(rows
                    .as_array()
                    .and_then(|list| list.first().cloned())
                    .unwrap_or(Value::Null))
            }
        }
    }

    pub async fn change_term(&self, system: &str, term: &str, patch: Value) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .update_term(
                    system,
                    term,
                    pick(&patch, "word"),
                    pick(&patch, "definition"),
                    pick(&patch, "lifecycle_status_id"),
                    Some(self.user()),
                )
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "PATCH",
                    &format!("/v1/knowledge-based-systems/{system}/items/{term}"),
                    Some(patch),
                )
                .await
            }
        }
    }

    pub async fn drop_term(&self, system: &str, term: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .delete_term(system, term, Some(self.user()))
                .map(|_| Value::Null)
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "DELETE",
                    &format!("/v1/knowledge-based-systems/{system}/items/{term}"),
                    None,
                )
                .await
            }
        }
    }

    /* ---------- concept schemes ---------- */

    pub async fn set_levels(&self, system: &str, levels: &[&str]) -> Answer {
        let levels: Vec<String> = levels.iter().map(|l| l.to_string()).collect();
        match self {
            Api::Library { db, .. } => db
                .set_levels(system, &levels, Some(self.user()))
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "PUT",
                    &format!("/v1/knowledge-based-systems/{system}/levels"),
                    Some(json!({ "levels": levels })),
                )
                .await
            }
        }
    }

    /// Add a concept. `body` takes the same keys as the REST body:
    /// pref_label, alt_labels, definition, broader_id, lifecycle_status_id.
    pub async fn add_concept(&self, system: &str, body: Value) -> Answer {
        match self {
            Api::Library { db, .. } => {
                let alt: Vec<String> = body
                    .get("alt_labels")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                db.create_concept(
                    system,
                    pick(&body, "pref_label").unwrap_or_default(),
                    &alt,
                    pick(&body, "definition").unwrap_or_default(),
                    pick(&body, "broader_id"),
                    pick(&body, "lifecycle_status_id").unwrap_or(conexus::LIFECYCLE_DRAFT_ID),
                    Some(self.user()),
                )
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error)
            }
            Api::Rest { .. } => {
                self.json(
                    "POST",
                    &format!("/v1/knowledge-based-systems/{system}/concepts"),
                    Some(body),
                )
                .await
            }
        }
    }

    pub async fn concept(&self, system: &str, concept: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .get_concept(system, concept)
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "GET",
                    &format!("/v1/knowledge-based-systems/{system}/concepts/{concept}"),
                    None,
                )
                .await
            }
        }
    }

    pub async fn concepts(&self, system: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .list_concepts(system)
                .map(|rows| serde_json::to_value(rows).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "GET",
                    &format!("/v1/knowledge-based-systems/{system}/concepts"),
                    None,
                )
                .await
            }
        }
    }

    pub async fn narrower(&self, system: &str, concept: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .narrower_concepts(system, Some(concept))
                .map(|rows| serde_json::to_value(rows).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "GET",
                    &format!("/v1/knowledge-based-systems/{system}/concepts?broader={concept}"),
                    None,
                )
                .await
            }
        }
    }

    pub async fn concepts_by_label(&self, system: &str, label: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .find_concepts_by_label(system, label)
                .map(|rows| serde_json::to_value(rows).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "GET",
                    &format!(
                        "/v1/knowledge-based-systems/{system}/concepts?label={}",
                        label.replace(' ', "%20")
                    ),
                    None,
                )
                .await
            }
        }
    }

    pub async fn change_concept(&self, system: &str, concept: &str, patch: Value) -> Answer {
        match self {
            Api::Library { db, .. } => {
                let change = ConceptChange {
                    pref_label: pick(&patch, "pref_label").map(String::from),
                    alt_labels: patch
                        .get("alt_labels")
                        .and_then(|v| serde_json::from_value(v.clone()).ok()),
                    definition: pick(&patch, "definition").map(String::from),
                    // Present and null is "make it a top concept"; left out is
                    // "leave it where it is".
                    broader_id: patch
                        .get("broader_id")
                        .map(|v| v.as_str().map(String::from)),
                    lifecycle_status_id: pick(&patch, "lifecycle_status_id").map(String::from),
                };
                db.update_concept(system, concept, &change, Some(self.user()))
                    .map(|row| serde_json::to_value(row).unwrap())
                    .map_err(from_error)
            }
            Api::Rest { .. } => {
                self.json(
                    "PATCH",
                    &format!("/v1/knowledge-based-systems/{system}/concepts/{concept}"),
                    Some(patch),
                )
                .await
            }
        }
    }

    pub async fn drop_concept(&self, system: &str, concept: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .delete_concept(system, concept, Some(self.user()))
                .map(|_| Value::Null)
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "DELETE",
                    &format!("/v1/knowledge-based-systems/{system}/concepts/{concept}"),
                    None,
                )
                .await
            }
        }
    }

    pub async fn tree(&self, system: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .concept_tree(system)
                .map(|rows| serde_json::to_value(rows).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "GET",
                    &format!("/v1/knowledge-based-systems/{system}/tree"),
                    None,
                )
                .await
            }
        }
    }

    pub async fn turtle(&self, system: &str, base: Option<&str>, published: bool) -> Result<String, Fault> {
        match self {
            Api::Library { db, .. } => db
                .export_turtle(system, base, published)
                .map_err(from_error),
            Api::Rest { .. } => {
                let mut query = Vec::new();
                if let Some(base) = base {
                    query.push(format!("base={}", base.replace(' ', "%20")));
                }
                if published {
                    query.push("published=1".to_string());
                }
                let query = if query.is_empty() {
                    String::new()
                } else {
                    format!("?{}", query.join("&"))
                };
                self.call(
                    "GET",
                    &format!("/v1/knowledge-based-systems/{system}/export.ttl{query}"),
                    None,
                )
                .await
            }
        }
    }

    pub async fn concepts_report(&self, system: &str) -> Result<String, Fault> {
        match self {
            Api::Library { db, .. } => db
                .report_html("concepts", Some(system), &report_header())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.call(
                    "GET",
                    &format!("/v1/knowledge-based-systems/{system}/reports/concepts"),
                    None,
                )
                .await
            }
        }
    }

    /* ---------- history ---------- */

    pub async fn versions(&self, object: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .list_versions(object)
                .map(|rows| serde_json::to_value(rows).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json("GET", &format!("/v1/objects/{object}/versions"), None)
                    .await
            }
        }
    }

    pub async fn restore(&self, object: &str, version: i64) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .restore_version(object, version, Some(self.user()))
                .map(|_| Value::Null)
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "POST",
                    &format!("/v1/objects/{object}/restore"),
                    Some(json!({ "version_number": version })),
                )
                .await
            }
        }
    }

    /* ---------- reports ---------- */

    pub async fn system_report(&self, system: &str) -> Result<String, Fault> {
        match self {
            Api::Library { db, .. } => db
                .report_html("terms", Some(system), &report_header())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.call(
                    "GET",
                    &format!("/v1/knowledge-based-systems/{system}/reports/terms"),
                    None,
                )
                .await
            }
        }
    }

    pub async fn overview_report(&self) -> Result<String, Fault> {
        match self {
            Api::Library { db, .. } => db
                .report_html("overview", None, &report_header())
                .map_err(from_error),
            Api::Rest { .. } => self.call("GET", "/v1/reports/overview", None).await,
        }
    }
}

fn report_header() -> conexus::ReportHeader {
    conexus::ReportHeader {
        project_name: "Test".into(),
        logo_src: None,
    }
}

/* ---------- small helpers a scenario reads better with ---------- */

pub fn id_of(value: &Value) -> String {
    value["id"].as_str().expect("id").to_string()
}

pub fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_string()
}

pub fn count(value: &Value) -> usize {
    value.as_array().map(|rows| rows.len()).unwrap_or(0)
}

/// The preferred labels in a list of concepts, in the order given back.
pub fn labels(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .map(|row| text(row, "pref_label"))
        .collect()
}

/// The words in a list of terms, in the order the store gave them back.
pub fn words(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .map(|row| text(row, "word"))
        .collect()
}
