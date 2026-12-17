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
use conexus::{Conexus, ConexusError};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

/// What went wrong, in words both drivers can agree on.
#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    /// No such system, term, version, or report.
    NotFound,
    /// The request made sense but the store will not take it: a word that is
    /// already there, items on a system that does not hold items, a list that
    /// is already promoted, a promotion with a problem, or a concept id that
    /// was used before.
    Conflict,
    /// The caller sent something the server will not hold: blank, too long,
    /// or in the wrong form.
    Refused,
    Other(String),
}

pub type Answer = Result<Value, Fault>;

fn from_error(error: ConexusError) -> Fault {
    match error {
        ConexusError::NotFound => Fault::NotFound,
        ConexusError::NotGlossary
        | ConexusError::DuplicateWord
        | ConexusError::NotSkos
        | ConexusError::AlreadyPromoted
        | ConexusError::PromotionBlocked(_)
        | ConexusError::ConceptIdTaken(_)
        | ConexusError::ConceptIdFixed
        | ConexusError::LabelTaken(_) => Fault::Conflict,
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

    /// Add a term with everything a caller may say about it: the body is the
    /// same JSON either way. This is how a caller names its own concept id.
    pub async fn add_term_with(&self, system: &str, body: Value) -> Answer {
        match self {
            Api::Library { db, .. } => {
                let new: conexus::NewTerm = serde_json::from_value(body)
                    .map_err(|error| Fault::Other(error.to_string()))?;
                db.create_term_with(system, &new, Some(self.user()))
                    .map(|row| serde_json::to_value(row).unwrap())
                    .map_err(from_error)
            }
            Api::Rest { .. } => {
                self.json(
                    "POST",
                    &format!("/v1/knowledge-based-systems/{system}/items"),
                    Some(body),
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

    /// Find a text in every list.
    pub async fn search(&self, text: &str) -> Answer {
        match self {
            Api::Library { db, .. } => db
                .search_terms(text)
                .map(|rows| serde_json::to_value(rows).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                let query: String = url_escape(text);
                self.json("GET", &format!("/v1/search?q={query}"), None).await
            }
        }
    }

    /// Make a taxonomy over a glossary.
    pub async fn make_taxonomy(&self, name: &str, glossary: &str) -> Answer {
        let strategy = "Each term sits below the term it is a part of.";
        match self {
            Api::Library { db, user, .. } => db
                .create_taxonomy(name, "", glossary, strategy, conexus::LIFECYCLE_DRAFT_ID, Some(user))
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                self.json(
                    "POST",
                    "/v1/knowledge-based-systems",
                    Some(json!({
                        "name": name,
                        "type": "taxonomy",
                        "glossary_id": glossary,
                        "taxonomy_hierarchy_strategy": strategy,
                    })),
                )
                .await
            }
        }
    }

    /// Put a list away, or bring it back.
    pub async fn archive(&self, system: &str, archived: bool) -> Answer {
        match self {
            Api::Library { db, user, .. } => db
                .set_system_archived(system, archived, Some(user))
                .map(|row| serde_json::to_value(row).unwrap())
                .map_err(from_error),
            Api::Rest { .. } => {
                let step = if archived { "archive" } else { "restore" };
                self.json(
                    "POST",
                    &format!("/v1/knowledge-based-systems/{system}/{step}"),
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
                // a list of one so the shape never changes. A word may hold a
                // space, and a space cannot go into an address as it is.
                let word = word.replace(' ', "%20");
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
            Api::Library { db, .. } => {
                let patch: conexus::TermPatch = serde_json::from_value(patch)
                    .map_err(|error| Fault::Other(error.to_string()))?;
                db.update_term_with(system, term, &patch, Some(self.user()))
                    .map(|row| serde_json::to_value(row).unwrap())
                    .map_err(from_error)
            }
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

    /* ---------- promotion and export ---------- */

    /// Promote a list, or with `"dry_run": true` ask what that would do. The
    /// body is the one the REST route takes. A dry run answers with the
    /// preview, and a real promotion answers with the promoted list.
    pub async fn promote(&self, system: &str, body: Value) -> Answer {
        match self {
            Api::Library { db, .. } => {
                // The library names the target in the function, and REST names
                // it in the body. Any other target is refused either way.
                if pick(&body, "to") != Some(conexus::TYPE_SKOS) {
                    db.get_system(system).map_err(from_error)?;
                    return Err(Fault::Refused);
                }
                let dry_run = body["dry_run"].as_bool().unwrap_or(false);
                let request: conexus::PromotionRequest = serde_json::from_value(json!({
                    "namespace": body.get("namespace").cloned().unwrap_or(json!("")),
                    "prefix": body.get("prefix").cloned().unwrap_or(json!("")),
                    "concept_ids": body.get("concept_ids").cloned().unwrap_or(json!({})),
                }))
                .map_err(|error| Fault::Other(error.to_string()))?;
                if dry_run {
                    db.preview_promotion(system, &request)
                        .map(|preview| serde_json::to_value(preview).unwrap())
                        .map_err(from_error)
                } else {
                    db.promote_to_skos(system, &request, Some(self.user()))
                        .map(|row| serde_json::to_value(row).unwrap())
                        .map_err(from_error)
                }
            }
            Api::Rest { .. } => {
                self.json(
                    "POST",
                    &format!("/v1/knowledge-based-systems/{system}/promote"),
                    Some(body),
                )
                .await
            }
        }
    }

    /// A SKOS list as a SKOS file in Turtle.
    pub async fn export_turtle(&self, system: &str) -> Result<String, Fault> {
        match self {
            Api::Library { db, .. } => db.export_turtle(system).map_err(from_error),
            Api::Rest { .. } => {
                self.call(
                    "GET",
                    &format!("/v1/knowledge-based-systems/{system}/export?format=turtle"),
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

/// The words in a list of terms, in the order the store gave them back.
pub fn words(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .map(|row| text(row, "word"))
        .collect()
}

/// A text made safe to put in a query string.
fn url_escape(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
