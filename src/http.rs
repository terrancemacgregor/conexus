use std::sync::Mutex;

use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::error::ConexusError;
use crate::extract;
use crate::models::{
    ConceptChange, LIFECYCLE_DRAFT_ID, LIMIT_ALT_LABELS, LIMIT_API_KEY, LIMIT_BASE_URL,
    LIMIT_DEFINITION, LIMIT_DESCRIPTION, LIMIT_DOCUMENT, LIMIT_LABEL, LIMIT_LANGUAGE, LIMIT_LEVELS,
    LIMIT_LONG_DESCRIPTION, LIMIT_MODEL, LIMIT_NAME, LIMIT_USER, LIMIT_WORD,
};
use crate::report::{ReportFragment, ReportHeader, REPORTS};
use crate::store::Conexus;

#[derive(Clone)]
pub struct AppState {
    pub db: std::sync::Arc<Mutex<Conexus>>,
    pub project_name: String,
}

/// Who is making this change. The server has no login, so the caller says who
/// it is with an `X-Conexus-User` header. A caller that says nothing is stored
/// as unknown rather than being turned away.
pub const USER_HEADER: &str = "x-conexus-user";

pub struct Author(pub Option<String>);

impl Author {
    pub fn as_deref(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Author {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let name = parts
            .headers
            .get(USER_HEADER)
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| value.chars().take(LIMIT_USER).collect());
        Ok(Author(name))
    }
}

impl IntoResponse for ConexusError {
    fn into_response(self) -> Response {
        let status = match self {
            ConexusError::NotFound => StatusCode::NOT_FOUND,
            ConexusError::NotTermsList | ConexusError::DuplicateWord => StatusCode::CONFLICT,
            // The request made sense, but the scheme will not take it as it
            // stands: a label in use, a loop, too deep, or a branch in the way.
            ConexusError::NotConceptScheme
            | ConexusError::DuplicateLabel
            | ConexusError::LabelClash
            | ConexusError::Loop
            | ConexusError::TooDeep
            | ConexusError::HasNarrower => StatusCode::CONFLICT,
            ConexusError::TooMany(_, _) | ConexusError::Invalid(_, _) => StatusCode::BAD_REQUEST,
            // The caller sent something the server will not hold: blank where a
            // word is needed, or more text than the field takes.
            ConexusError::Blank(_) | ConexusError::TooLong(_, _) => StatusCode::BAD_REQUEST,
            // Nothing is wrong with the request. This machine is not set up to
            // call a model yet, so the caller is told to go and set one up.
            ConexusError::NoProvider => StatusCode::CONFLICT,
            // We reached the model service and it failed. That is not this
            // server's fault, and a caller should not retry the same way.
            ConexusError::Provider(_) => StatusCode::BAD_GATEWAY,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let body = serde_json::json!({ "error": self.to_string() });
        (status, Json(body)).into_response()
    }
}

#[derive(Deserialize)]
pub struct SystemCreate {
    pub name: String,
    pub description: Option<String>,
    #[serde(rename = "type")]
    pub system_type: String,
    pub supported_language: Option<String>,
    pub lifecycle_status_id: Option<String>,
}

#[derive(Deserialize)]
pub struct SystemPatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub long_description: Option<String>,
    pub supported_language: Option<String>,
    pub lifecycle_status_id: Option<String>,
}

#[derive(Deserialize)]
pub struct ItemCreate {
    pub word: String,
    pub definition: String,
    pub lifecycle_status_id: Option<String>,
}

#[derive(Deserialize)]
pub struct ItemPatch {
    pub word: Option<String>,
    pub definition: Option<String>,
    pub lifecycle_status_id: Option<String>,
}

#[derive(Deserialize)]
pub struct ItemQuery {
    pub word: Option<String>,
}

/* ---------- concept schemes ---------- */

#[derive(Deserialize)]
pub struct ConceptCreate {
    pub pref_label: String,
    #[serde(default)]
    pub alt_labels: Vec<String>,
    #[serde(default)]
    pub definition: String,
    /// The concept to sit under. Left out or null, the new concept is a top
    /// concept.
    pub broader_id: Option<String>,
    pub lifecycle_status_id: Option<String>,
}

/// A field that may be left out, set to null, or set to a value, which are
/// three different things for the parent of a concept.
fn present<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
pub struct ConceptPatch {
    pub pref_label: Option<String>,
    pub alt_labels: Option<Vec<String>>,
    pub definition: Option<String>,
    /// Left out, the concept stays where it is. Null makes it a top concept.
    /// An id moves it under that concept.
    #[serde(default, deserialize_with = "present")]
    pub broader_id: Option<Option<String>>,
    pub lifecycle_status_id: Option<String>,
}

impl ConceptPatch {
    fn change(self) -> ConceptChange {
        ConceptChange {
            pref_label: self.pref_label,
            alt_labels: self.alt_labels,
            definition: self.definition,
            broader_id: self.broader_id,
            lifecycle_status_id: self.lifecycle_status_id,
        }
    }
}

#[derive(Deserialize)]
pub struct ConceptQuery {
    /// Look concepts up by a preferred or alternative label.
    pub label: Option<String>,
    /// List only the concepts directly under this one.
    pub broader: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct LevelsBody {
    pub levels: Vec<String>,
}

#[derive(Deserialize)]
pub struct ExportQuery {
    pub base: Option<String>,
    pub published: Option<String>,
}

#[derive(Deserialize)]
pub struct RestoreBody {
    pub version_number: i64,
}

/* ---------- the extract tool ----------
   Set up which model this machine calls, read a document with it, and load what
   it found onto a terms list. The key stays in the local database and is never
   sent back out of the server. */

#[derive(Deserialize)]
pub struct ExtractBody {
    /// The document, as text. The editor reads the file in the browser and
    /// sends what is in it, so the server never touches the file system.
    pub text: String,
    pub filename: Option<String>,
    /// Compare what is found against this list. Left out, everything comes back
    /// marked new.
    pub system_id: Option<String>,
    /// Ask a model to read the prose as well. Default true. Set false for the
    /// plain reading pass only, which costs nothing and calls nobody.
    pub use_model: Option<bool>,
}

/// One word found in a document, with what the target list already says about
/// it. `status` is `new`, `same`, or `different`.
#[derive(Serialize)]
pub struct Found {
    pub word: String,
    pub definition: String,
    pub source: String,
    pub found_by: String,
    pub status: &'static str,
    /// Set when the word is already on the list.
    pub term_id: Option<String>,
    pub current_definition: Option<String>,
}

#[derive(Deserialize)]
pub struct ImportTerm {
    pub word: String,
    pub definition: String,
    /// Set to change a term already on the list. Left out, a new draft term is
    /// created.
    pub term_id: Option<String>,
}

#[derive(Deserialize)]
pub struct ImportBody {
    pub terms: Vec<ImportTerm>,
}

#[derive(Serialize)]
pub struct ImportFailure {
    pub word: String,
    pub error: String,
}

/// `?fragment=1` asks for the body of a report with no page around it. The
/// editor uses it to draw a report in its middle panel; a browser tab asking
/// for the same address with no query gets the full branded page.
#[derive(Deserialize)]
pub struct ReportQuery {
    pub fragment: Option<String>,
}

impl ReportQuery {
    fn wants_fragment(&self) -> bool {
        matches!(self.fragment.as_deref(), Some("1") | Some("true"))
    }
}

/// The visual editor. One page, no build step, served from the binary.
const EDITOR_HTML: &str = include_str!("ui/index.html");

/// Brand mark, served from the binary so the editor needs no asset folder.
const LOGO_PNG: &[u8] = include_bytes!("ui/conexus.png");

/// Tab icons. One icon for every background: a white mark on a brand blue
/// tile, so nothing has to guess at the colour behind it. The rest are
/// fallbacks for browsers that want a bitmap. All of these are built by
/// scripts/build-design-assets.sh.
const FAVICON_SVG: &[u8] = include_bytes!("ui/favicon.svg");
const FAVICON_ICO: &[u8] = include_bytes!("ui/favicon.ico");
const FAVICON_PNG: &[u8] = include_bytes!("ui/favicon-32.png");
const APPLE_TOUCH_PNG: &[u8] = include_bytes!("ui/apple-touch-icon.png");

/// One day. Long enough to save the round trip, short enough that a rebuild
/// reaches people quickly.
const ASSET_CACHE: &str = "public, max-age=86400";

/// The full API contract, served from the binary so a reader never has to go
/// looking for the file in the source tree.
const OPENAPI_YAML: &str = include_str!("../api/conexus-openapi.yaml");

/// One address this server answers.
#[derive(Serialize)]
pub struct Endpoint {
    pub method: &'static str,
    pub path: &'static str,
    pub group: &'static str,
    pub summary: &'static str,
    /// A body to start from when somebody tries this endpoint out from the
    /// API page. Empty for the ones that take no body.
    pub body: &'static str,
}

/// Every address, grouped the way a reader would look for them. Add a line
/// here when you add a route below: the editor draws its API page from this
/// list, so an endpoint missing here is invisible to anybody reading the app.
pub const ENDPOINTS: &[Endpoint] = &[
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems",
        group: "Knowledge systems",
        summary: "Every knowledge system, name order.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/knowledge-based-systems",
        group: "Knowledge systems",
        summary: "Make one. Body: name, type, and optional description, supported_language, lifecycle_status_id.",
        body: "{\n  \"name\": \"Workshop glossary\",\n  \"description\": \"The words the parts desk uses with customers.\",\n  \"type\": \"terms-list\"\n}",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}",
        group: "Knowledge systems",
        summary: "One knowledge system.",
        body: "",
    },
    Endpoint {
        method: "PATCH",
        path: "/v1/knowledge-based-systems/{id}",
        group: "Knowledge systems",
        summary: "Change the name, short description, detailed description, language, or status. Send only what changes.",
        body: "{\n  \"description\": \"What this list is for.\"\n}",
    },
    Endpoint {
        method: "DELETE",
        path: "/v1/knowledge-based-systems/{id}",
        group: "Knowledge systems",
        summary: "Delete it and every term in it.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/items",
        group: "Terms",
        summary: "Every term. Add ?word=Tire to look one up by its word.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/knowledge-based-systems/{id}/items",
        group: "Terms",
        summary: "Add a term. Body: word, definition, and optional lifecycle_status_id.",
        body: "{\n  \"word\": \"Tire\",\n  \"definition\": \"The rubber covering on a wheel that meets the road.\"\n}",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/items/{itemId}",
        group: "Terms",
        summary: "One term.",
        body: "",
    },
    Endpoint {
        method: "PATCH",
        path: "/v1/knowledge-based-systems/{id}/items/{itemId}",
        group: "Terms",
        summary: "Change the word, the definition, or the status.",
        body: "{\n  \"definition\": \"A rubber cover on a wheel.\"\n}",
    },
    Endpoint {
        method: "DELETE",
        path: "/v1/knowledge-based-systems/{id}/items/{itemId}",
        group: "Terms",
        summary: "Delete one term.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/knowledge-based-systems/{id}/import",
        group: "Terms",
        summary: "Put a batch of terms on the list. New ones go on as drafts. Body: terms, each with word and definition, plus term_id to change one already there.",
        body: "{\n  \"terms\": [\n    { \"word\": \"Hazard\", \"definition\": \"Anything that can cause harm to a person or to equipment.\" }\n  ]\n}",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/levels",
        group: "Concepts",
        summary: "The level names of a concept scheme, top first.",
        body: "",
    },
    Endpoint {
        method: "PUT",
        path: "/v1/knowledge-based-systems/{id}/levels",
        group: "Concepts",
        summary: "Name the levels, top first. Nothing may sit below the last one. An empty list takes the levels away. Body: levels.",
        body: "{\n  \"levels\": [\"Component\", \"Feature\", \"Subfeature\"]\n}",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/concepts",
        group: "Concepts",
        summary: "Every concept. Add ?label=Blog to look one up by any of its labels, or ?broader=<id> for the ones under a concept.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/knowledge-based-systems/{id}/concepts",
        group: "Concepts",
        summary: "Add a concept. Body: pref_label, and optional alt_labels, definition, broader_id, lifecycle_status_id.",
        body: "{\n  \"pref_label\": \"Blog\",\n  \"definition\": \"The articles we publish, and everything a reader can do with them.\"\n}",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/concepts/{conceptId}",
        group: "Concepts",
        summary: "One concept.",
        body: "",
    },
    Endpoint {
        method: "PATCH",
        path: "/v1/knowledge-based-systems/{id}/concepts/{conceptId}",
        group: "Concepts",
        summary: "Change the labels, the definition, or the status, or move it. broader_id null makes it a top concept.",
        body: "{\n  \"alt_labels\": [\"Audio\"]\n}",
    },
    Endpoint {
        method: "DELETE",
        path: "/v1/knowledge-based-systems/{id}/concepts/{conceptId}",
        group: "Concepts",
        summary: "Delete one concept. Refused while concepts sit under it.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/tree",
        group: "Concepts",
        summary: "The whole scheme as nested JSON, with each concept's depth and level.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/export.ttl",
        group: "Concepts",
        summary: "The scheme as SKOS in Turtle. Add ?base=https://example.com/product/ for web addresses, and ?published=1 to leave drafts out.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/tools",
        group: "Tools",
        summary: "Every tool this server has.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/tools/providers",
        group: "Tools",
        summary: "The model services this server knows how to call, with their addresses.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/tools/extract/config",
        group: "Tools",
        summary: "Which model this machine calls, read only. Never the key, only its last four characters. Change it with `conexus model set`.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/tools/extract",
        group: "Tools",
        summary: "Read a document and say which terms it defines. Writes nothing. Body: text, and optional filename, system_id, use_model.",
        body: "{\n  \"text\": \"Hazard: anything that can cause harm to a person or to equipment.\",\n  \"filename\": \"handbook.md\"\n}",
    },
    Endpoint {
        method: "GET",
        path: "/v1/objects/{objectId}/versions",
        group: "History",
        summary: "Every saved version of one thing, oldest first, with who changed it.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/objects/{objectId}/restore",
        group: "History",
        summary: "Put a thing back to an earlier version. Body: version_number.",
        body: "{\n  \"version_number\": 1\n}",
    },
    Endpoint {
        method: "GET",
        path: "/v1/reports",
        group: "Reports",
        summary: "Every report this server can draw.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/reports/{reportId}",
        group: "Reports",
        summary: "One report about the project, as HTML. Add ?fragment=1 for the body alone.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/reports/{reportId}",
        group: "Reports",
        summary: "One report about one knowledge system, as HTML.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/lifecycle-statuses",
        group: "Lookups",
        summary: "Draft, published, and deprecation, with their ids.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/limits",
        group: "Lookups",
        summary: "How long each field may be, in characters.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/endpoints",
        group: "Lookups",
        summary: "This list.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/openapi.yaml",
        group: "Lookups",
        summary: "The whole contract, as OpenAPI.",
        body: "",
    },
];

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(editor))
        .route("/logo.png", get(logo))
        .route("/favicon.svg", get(favicon_svg))
        .route("/favicon.ico", get(favicon_ico))
        .route("/favicon-32.png", get(favicon_png))
        .route("/apple-touch-icon.png", get(apple_touch))
        .route("/v1/lifecycle-statuses", get(list_lifecycle_statuses))
        // What the server will hold, and what it answers. The editor reads
        // both at start up so it can stop bad input early and show the API.
        .route("/v1/limits", get(limits))
        .route("/v1/endpoints", get(list_endpoints))
        .route("/v1/openapi.yaml", get(openapi))
        .route(
            "/v1/knowledge-based-systems",
            get(list_systems).post(create_system),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}",
            get(get_system).patch(patch_system).delete(delete_system),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/items",
            get(list_items).post(create_item),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/items/{item_id}",
            get(get_item).patch(patch_item).delete(delete_item),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/import",
            post(import_terms),
        )
        // Concept schemes, the second knowledge type.
        .route(
            "/v1/knowledge-based-systems/{system_id}/levels",
            get(get_levels).put(put_levels),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/concepts",
            get(list_concepts).post(create_concept),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/concepts/{concept_id}",
            get(get_concept).patch(patch_concept).delete(delete_concept),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/tree",
            get(concept_tree),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/export.ttl",
            get(export_turtle),
        )
        // Tools. The extract tool reads a document and says what it defines.
        // Its setup lives on this machine and never leaves it.
        .route("/v1/tools", get(list_tools))
        .route("/v1/tools/providers", get(list_providers))
        // Read only. Changing the setup is `conexus model set`, not an HTTP
        // call: see the note on the handler.
        .route("/v1/tools/extract/config", get(get_extract_config))
        .route("/v1/tools/extract", post(run_extract))
        // Reports. `/v1/reports` says what reports exist, so the editor can
        // list them without knowing their names in advance.
        .route("/v1/reports", get(list_reports))
        .route("/v1/reports/{report_id}", get(project_report))
        .route(
            "/v1/knowledge-based-systems/{system_id}/reports/{report_id}",
            get(system_scoped_report),
        )
        // The first name for the one system report. Kept so old links work.
        .route(
            "/v1/knowledge-based-systems/{system_id}/report",
            get(system_report),
        )
        .route("/v1/objects/{object_id}/versions", get(list_versions))
        .route("/v1/objects/{object_id}/restore", post(restore_object))
        // Editor deep links: /help, /r, /r/<report>, /k/<system>,
        // /k/<system>/t/<term> and /k/<system>/r/<report>. The page routes
        // itself, so every one of these serves the same HTML.
        .route("/docs", get(editor))
        .route("/docs/{topic}", get(editor))
        .route("/api/{group}", get(editor))
        .route("/tools", get(editor))
        .route("/tools/{tool}", get(editor))
        .route("/k/{system_id}/import", get(editor))
        // The first names for the documentation. Kept so old links work.
        .route("/help", get(editor))
        .route("/api", get(editor))
        .route("/r", get(editor))
        .route("/r/{report_id}", get(editor))
        .route("/k/{system_id}", get(editor))
        .route("/k/{system_id}/t/{term_id}", get(editor))
        .route("/k/{system_id}/c/{concept_id}", get(editor))
        .route("/k/{system_id}/about", get(editor))
        .route("/k/{system_id}/r/{report_id}", get(editor))
        .with_state(state)
}

async fn editor() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        EDITOR_HTML,
    )
}

/// Serve one of the built in images.
fn asset(content_type: &'static str, bytes: &'static [u8]) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, ASSET_CACHE),
        ],
        bytes,
    )
}

async fn logo() -> impl IntoResponse {
    asset("image/png", LOGO_PNG)
}

async fn favicon_svg() -> impl IntoResponse {
    asset("image/svg+xml", FAVICON_SVG)
}

async fn favicon_ico() -> impl IntoResponse {
    asset("image/x-icon", FAVICON_ICO)
}

async fn favicon_png() -> impl IntoResponse {
    asset("image/png", FAVICON_PNG)
}

async fn apple_touch() -> impl IntoResponse {
    asset("image/png", APPLE_TOUCH_PNG)
}

async fn limits() -> impl IntoResponse {
    Json(serde_json::json!({
        "name": LIMIT_NAME,
        "description": LIMIT_DESCRIPTION,
        "long_description": LIMIT_LONG_DESCRIPTION,
        "language": LIMIT_LANGUAGE,
        "word": LIMIT_WORD,
        "definition": LIMIT_DEFINITION,
        "label": LIMIT_LABEL,
        "alt_labels": LIMIT_ALT_LABELS,
        "levels": LIMIT_LEVELS,
        "user": LIMIT_USER,
        "document": LIMIT_DOCUMENT,
        "base_url": LIMIT_BASE_URL,
        "model": LIMIT_MODEL,
        "api_key": LIMIT_API_KEY,
    }))
}

async fn list_endpoints() -> impl IntoResponse {
    Json(ENDPOINTS)
}

async fn openapi() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/yaml; charset=utf-8")],
        OPENAPI_YAML,
    )
}

async fn list_lifecycle_statuses(
    State(state): State<AppState>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.list_lifecycle_statuses()?))
}

async fn list_systems(State(state): State<AppState>) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.list_systems()?))
}

async fn create_system(
    State(state): State<AppState>,
    author: Author,
    Json(body): Json<SystemCreate>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let system = db.create_system(
        &body.name,
        body.description.as_deref().unwrap_or(""),
        &body.system_type,
        body.supported_language.as_deref().unwrap_or("en"),
        body.lifecycle_status_id
            .as_deref()
            .unwrap_or(LIFECYCLE_DRAFT_ID),
        author.as_deref(),
    )?;
    Ok((StatusCode::CREATED, Json(system)))
}

async fn get_system(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.get_system(&system_id)?))
}

async fn patch_system(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    author: Author,
    Json(body): Json<SystemPatch>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.update_system(
        &system_id,
        body.name.as_deref(),
        body.description.as_deref(),
        body.long_description.as_deref(),
        body.supported_language.as_deref(),
        body.lifecycle_status_id.as_deref(),
        author.as_deref(),
    )?))
}

async fn delete_system(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.delete_system(&system_id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_items(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    Query(query): Query<ItemQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    if let Some(word) = query.word {
        return Ok(Json(vec![db.get_term_by_word(&system_id, &word)?]).into_response());
    }
    Ok(Json(db.list_terms(&system_id)?).into_response())
}

async fn create_item(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    author: Author,
    Json(body): Json<ItemCreate>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let term = db.create_term(
        &system_id,
        &body.word,
        &body.definition,
        body.lifecycle_status_id
            .as_deref()
            .unwrap_or(LIFECYCLE_DRAFT_ID),
        author.as_deref(),
    )?;
    Ok((StatusCode::CREATED, Json(term)))
}

async fn get_item(
    State(state): State<AppState>,
    Path((system_id, item_id)): Path<(String, String)>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.get_term(&system_id, &item_id)?))
}

async fn patch_item(
    State(state): State<AppState>,
    Path((system_id, item_id)): Path<(String, String)>,
    author: Author,
    Json(body): Json<ItemPatch>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.update_term(
        &system_id,
        &item_id,
        body.word.as_deref(),
        body.definition.as_deref(),
        body.lifecycle_status_id.as_deref(),
        author.as_deref(),
    )?))
}

async fn delete_item(
    State(state): State<AppState>,
    Path((system_id, item_id)): Path<(String, String)>,
    author: Author,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.delete_term(&system_id, &item_id, author.as_deref())?;
    Ok(StatusCode::NO_CONTENT)
}

/* ---------- concept schemes ---------- */

async fn get_levels(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let system = db.require_concept_scheme(&system_id)?;
    Ok(Json(LevelsBody {
        levels: system.levels,
    }))
}

async fn put_levels(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    author: Author,
    Json(body): Json<LevelsBody>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.set_levels(&system_id, &body.levels, author.as_deref())?))
}

async fn list_concepts(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    Query(query): Query<ConceptQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    if let Some(label) = query.label {
        return Ok(Json(db.find_concepts_by_label(&system_id, &label)?));
    }
    if let Some(broader) = query.broader {
        return Ok(Json(db.narrower_concepts(&system_id, Some(&broader))?));
    }
    Ok(Json(db.list_concepts(&system_id)?))
}

async fn create_concept(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    author: Author,
    Json(body): Json<ConceptCreate>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let concept = db.create_concept(
        &system_id,
        &body.pref_label,
        &body.alt_labels,
        &body.definition,
        body.broader_id.as_deref(),
        body.lifecycle_status_id
            .as_deref()
            .unwrap_or(LIFECYCLE_DRAFT_ID),
        author.as_deref(),
    )?;
    Ok((StatusCode::CREATED, Json(concept)))
}

async fn get_concept(
    State(state): State<AppState>,
    Path((system_id, concept_id)): Path<(String, String)>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.require_concept_scheme(&system_id)?;
    Ok(Json(db.get_concept(&system_id, &concept_id)?))
}

async fn patch_concept(
    State(state): State<AppState>,
    Path((system_id, concept_id)): Path<(String, String)>,
    author: Author,
    Json(body): Json<ConceptPatch>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.update_concept(
        &system_id,
        &concept_id,
        &body.change(),
        author.as_deref(),
    )?))
}

async fn delete_concept(
    State(state): State<AppState>,
    Path((system_id, concept_id)): Path<(String, String)>,
    author: Author,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.delete_concept(&system_id, &concept_id, author.as_deref())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn concept_tree(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.concept_tree(&system_id)?))
}

async fn export_turtle(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    Query(query): Query<ExportQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let published = matches!(query.published.as_deref(), Some("1") | Some("true"));
    let turtle = db.export_turtle(&system_id, query.base.as_deref(), published)?;
    Ok(([(header::CONTENT_TYPE, "text/turtle; charset=utf-8")], turtle))
}

async fn list_reports() -> impl IntoResponse {
    Json(REPORTS)
}

/// Draw one report, either as a full branded page or as a bare body.
fn render_report(
    state: &AppState,
    report_id: &str,
    system_id: Option<&str>,
    query: &ReportQuery,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let html = if query.wants_fragment() {
        db.report_html(report_id, system_id, &ReportFragment)?
    } else {
        db.report_html(
            report_id,
            system_id,
            &ReportHeader {
                project_name: state.project_name.clone(),
                logo_src: None,
            },
        )?
    };
    Ok((
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    ))
}

async fn project_report(
    State(state): State<AppState>,
    Path(report_id): Path<String>,
    Query(query): Query<ReportQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    render_report(&state, &report_id, None, &query)
}

async fn system_scoped_report(
    State(state): State<AppState>,
    Path((system_id, report_id)): Path<(String, String)>,
    Query(query): Query<ReportQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    render_report(&state, &report_id, Some(&system_id), &query)
}

async fn system_report(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    Query(query): Query<ReportQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    render_report(&state, "terms", Some(&system_id), &query)
}

/* ---------- the extract tool ---------- */

/// What tools this server has, so the editor can draw them without knowing
/// their names in advance. The same idea as `/v1/reports`.
async fn list_tools() -> impl IntoResponse {
    Json(serde_json::json!([{
        "id": "extract",
        "label": "Read a document",
        "summary": "Find the terms a document defines and put them on a list as drafts.",
        "needs_model": true,
    }]))
}

/// The services this server knows how to call, for the picker on the setup
/// page. Anything not on this list still works: type an address and a model.
async fn list_providers() -> impl IntoResponse {
    let rows: Vec<_> = extract::PROVIDERS
        .iter()
        .map(|p| {
            serde_json::json!({
                "id": p.id,
                "label": p.label,
                "base_url": p.base_url,
                "key_url": p.key_url,
            })
        })
        .collect();
    Json(rows)
}

/// Which model this machine calls, read only. There is no way to change it from
/// here on purpose. This server has no authentication, so anything running on
/// the machine can call it, and a setup that could be written over HTTP would
/// let any of them quietly repoint the address at a service they own and have
/// your documents sent there. Setup is the command line's job:
/// `conexus model set`.
async fn get_extract_config(
    State(state): State<AppState>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let config = extract::config_from(&db)?;
    Ok(Json(extract::config_view(&config)))
}

/// Read a document and say what it defines. This writes nothing.
async fn run_extract(
    State(state): State<AppState>,
    Json(body): Json<ExtractBody>,
) -> Result<impl IntoResponse, ConexusError> {
    extract::check_size(&body.text)?;

    // The plain reading pass runs first and always. It calls nobody.
    let text_pass = extract::from_text(&body.text);

    // The model pass is best effort. A machine with no key set up still gets
    // everything the reading pass found, plus a line saying why there is no
    // more. Losing the whole run over a missing key would be the wrong trade.
    let want_model = body.use_model.unwrap_or(true);
    let config = {
        let db = state.db.lock().expect("db lock");
        extract::config_from(&db)?
    };
    let mut model_error: Option<String> = None;
    let mut model_pass = Vec::new();
    if want_model {
        if config.is_ready() {
            match extract::from_model(&config, &body.text).await {
                Ok(found) => model_pass = found,
                Err(error) => model_error = Some(error.to_string()),
            }
        } else {
            model_error = Some(ConexusError::NoProvider.to_string());
        }
    }

    let candidates = extract::merge(text_pass, model_pass);

    // Compare against the target list, if there is one.
    let db = state.db.lock().expect("db lock");
    let mut found = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let existing = match &body.system_id {
            Some(system_id) => match db.get_term_by_word(system_id, &candidate.word) {
                Ok(term) => Some(term),
                Err(ConexusError::NotFound) => None,
                Err(error) => return Err(error),
            },
            None => None,
        };
        let (status, term_id, current) = match existing {
            None => ("new", None, None),
            Some(term) => {
                let same = term.definition.trim() == candidate.definition.trim();
                (
                    if same { "same" } else { "different" },
                    Some(term.id),
                    Some(term.definition),
                )
            }
        };
        found.push(Found {
            word: candidate.word,
            definition: candidate.definition,
            source: candidate.source,
            found_by: candidate.found_by,
            status,
            term_id,
            current_definition: current,
        });
    }

    let count = |status: &str| found.iter().filter(|f| f.status == status).count();
    let counts = serde_json::json!({
        "total": found.len(),
        "new": count("new"),
        "same": count("same"),
        "different": count("different"),
        "from_text": found.iter().filter(|f| f.found_by == extract::FOUND_BY_TEXT).count(),
        "from_model": found.iter().filter(|f| f.found_by == extract::FOUND_BY_MODEL).count(),
    });

    Ok(Json(serde_json::json!({
        "filename": body.filename,
        "model_used": model_error.is_none() && want_model,
        "model_error": model_error,
        "counts": counts,
        "candidates": found,
    })))
}

/// Put approved words onto a list. New words go on as drafts, because a word
/// found in a file is a suggestion and only a person publishes. A word already
/// on the list is only changed when the caller names its id, which the editor
/// does only for a row the person picked.
async fn import_terms(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    author: Author,
    Json(body): Json<ImportBody>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let mut added = 0usize;
    let mut updated = 0usize;
    let mut failed: Vec<ImportFailure> = Vec::new();

    for term in body.terms {
        let result = match &term.term_id {
            Some(term_id) => db
                .update_term(
                    &system_id,
                    term_id,
                    None,
                    Some(&term.definition),
                    None,
                    author.as_deref(),
                )
                .map(|_| false),
            None => db
                .create_term(
                    &system_id,
                    &term.word,
                    &term.definition,
                    LIFECYCLE_DRAFT_ID,
                    author.as_deref(),
                )
                .map(|_| true),
        };
        match result {
            Ok(true) => added += 1,
            Ok(false) => updated += 1,
            Err(error) => failed.push(ImportFailure {
                word: term.word,
                error: error.to_string(),
            }),
        }
    }

    Ok(Json(serde_json::json!({
        "added": added,
        "updated": updated,
        "failed": failed,
    })))
}

async fn list_versions(
    State(state): State<AppState>,
    Path(object_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.list_versions(&object_id)?))
}

async fn restore_object(
    State(state): State<AppState>,
    Path(object_id): Path<String>,
    author: Author,
    Json(body): Json<RestoreBody>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.restore_version(&object_id, body.version_number, author.as_deref())?;
    Ok(StatusCode::NO_CONTENT)
}
