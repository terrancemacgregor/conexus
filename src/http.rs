use std::sync::Mutex;

use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::error::ConexusError;
use crate::models::LIFECYCLE_DRAFT_ID;
use crate::report::ReportHeader;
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
            .map(|value| value.chars().take(120).collect());
        Ok(Author(name))
    }
}

impl IntoResponse for ConexusError {
    fn into_response(self) -> Response {
        let status = match self {
            ConexusError::NotFound => StatusCode::NOT_FOUND,
            ConexusError::NotTermsList | ConexusError::DuplicateWord => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let body = serde_json::json!({ "error": self.to_string() });
        (status, Json(body)).into_response()
    }
}

#[derive(Deserialize)]
pub struct SystemCreate {
    pub name: String,
    #[serde(rename = "type")]
    pub system_type: String,
    pub supported_language: Option<String>,
    pub lifecycle_status_id: Option<String>,
}

#[derive(Deserialize)]
pub struct SystemPatch {
    pub name: Option<String>,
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

#[derive(Deserialize)]
pub struct RestoreBody {
    pub version_number: i64,
}

/// The visual editor. One page, no build step, served from the binary.
const EDITOR_HTML: &str = include_str!("ui/index.html");

/// Brand mark, served from the binary so the editor needs no asset folder.
const LOGO_PNG: &[u8] = include_bytes!("ui/conexus.png");

/// Tab icons. The SVG carries its own light and dark rule, so it covers both
/// modes on its own. The rest are fallbacks for browsers that want a bitmap.
/// All of these are built by scripts/build-design-assets.sh.
const FAVICON_SVG: &[u8] = include_bytes!("ui/favicon.svg");
const FAVICON_ICO: &[u8] = include_bytes!("ui/favicon.ico");
const FAVICON_LIGHT_PNG: &[u8] = include_bytes!("ui/favicon-light-32.png");
const FAVICON_DARK_PNG: &[u8] = include_bytes!("ui/favicon-dark-32.png");
const APPLE_TOUCH_PNG: &[u8] = include_bytes!("ui/apple-touch-icon.png");

/// One day. Long enough to save the round trip, short enough that a rebuild
/// reaches people quickly.
const ASSET_CACHE: &str = "public, max-age=86400";

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(editor))
        .route("/logo.png", get(logo))
        .route("/favicon.svg", get(favicon_svg))
        .route("/favicon.ico", get(favicon_ico))
        .route("/favicon-light-32.png", get(favicon_light))
        .route("/favicon-dark-32.png", get(favicon_dark))
        .route("/apple-touch-icon.png", get(apple_touch))
        .route("/v1/lifecycle-statuses", get(list_lifecycle_statuses))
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
            "/v1/knowledge-based-systems/{system_id}/report",
            get(system_report),
        )
        .route("/v1/reports/overview", get(overview_report))
        .route("/v1/objects/{object_id}/versions", get(list_versions))
        .route("/v1/objects/{object_id}/restore", post(restore_object))
        // Editor deep links: /help, /k/<system> and /k/<system>/t/<term>. The
        // page routes itself, so every one of these serves the same HTML.
        .route("/help", get(editor))
        .route("/k/{system_id}", get(editor))
        .route("/k/{system_id}/t/{term_id}", get(editor))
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

async fn favicon_light() -> impl IntoResponse {
    asset("image/png", FAVICON_LIGHT_PNG)
}

async fn favicon_dark() -> impl IntoResponse {
    asset("image/png", FAVICON_DARK_PNG)
}

async fn apple_touch() -> impl IntoResponse {
    asset("image/png", APPLE_TOUCH_PNG)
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

async fn system_report(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let html = db.terms_report_html(
        &system_id,
        &ReportHeader {
            project_name: state.project_name.clone(),
            logo_src: None,
        },
    )?;
    Ok((
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    ))
}

async fn overview_report(State(state): State<AppState>) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let html = db.overview_report_html(&ReportHeader {
        project_name: state.project_name.clone(),
        logo_src: None,
    })?;
    Ok((
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    ))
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
