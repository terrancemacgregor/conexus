use std::sync::Mutex;

use axum::extract::{Path, Query, State};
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

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(editor))
        .route("/logo.png", get(logo))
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
        // Editor deep links. The page routes itself, so every one of these
        // serves the same HTML. Static segments such as /v1 win over these.
        .route("/{system_id}", get(editor))
        .route("/{system_id}/{term_id}", get(editor))
        .with_state(state)
}

async fn editor() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        EDITOR_HTML,
    )
}

async fn logo() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        LOGO_PNG,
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
    Json(body): Json<SystemPatch>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.update_system(
        &system_id,
        body.name.as_deref(),
        body.supported_language.as_deref(),
        body.lifecycle_status_id.as_deref(),
        None,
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
    Json(body): Json<ItemPatch>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.update_term(
        &system_id,
        &item_id,
        body.word.as_deref(),
        body.definition.as_deref(),
        body.lifecycle_status_id.as_deref(),
        None,
    )?))
}

async fn delete_item(
    State(state): State<AppState>,
    Path((system_id, item_id)): Path<(String, String)>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.delete_term(&system_id, &item_id)?;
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
    Json(body): Json<RestoreBody>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.restore_version(&object_id, body.version_number, None)?;
    Ok(StatusCode::NO_CONTENT)
}
