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
    NewTerm, PromotionRequest, TermPatch, LIFECYCLE_DRAFT_ID, LIMIT_ALT_LABEL, LIMIT_ALT_LABELS,
    LIMIT_API_KEY, LIMIT_AUTHOR_NAME, LIMIT_AUTHOR_NOTES, LIMIT_BASE_URL, LIMIT_CONCEPT_ID,
    LIMIT_DEFINITION, LIMIT_DESCRIPTION, LIMIT_DOCUMENT, LIMIT_LANGUAGE, LIMIT_LONG_DESCRIPTION,
    LIMIT_MODEL, LIMIT_NAME, LIMIT_NAMESPACE, LIMIT_NOTATION, LIMIT_PREFIX, LIMIT_SOURCE_PUBLISHER,
    LIMIT_SOURCE_REFERENCE, LIMIT_SOURCE_URL, LIMIT_USER, LIMIT_WORD, TYPE_SKOS,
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

pub struct Caller(pub Option<String>);

impl Caller {
    pub fn as_deref(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Caller {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let name = parts
            .headers
            .get(USER_HEADER)
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| value.chars().take(LIMIT_USER).collect());
        Ok(Caller(name))
    }
}

impl IntoResponse for ConexusError {
    fn into_response(self) -> Response {
        // A blocked promotion answers with the whole preview, so the caller
        // reads every problem by name and not only one line about them.
        if let ConexusError::PromotionBlocked(preview) = &self {
            let mut body = serde_json::to_value(preview.as_ref()).unwrap_or_default();
            if let Some(fields) = body.as_object_mut() {
                fields.insert("error".into(), self.to_string().into());
            }
            return (StatusCode::CONFLICT, Json(body)).into_response();
        }
        let status = match self {
            ConexusError::NotFound => StatusCode::NOT_FOUND,
            ConexusError::NotGlossary | ConexusError::DuplicateWord => StatusCode::CONFLICT,
            // The request made sense, and the list as it stands will not take
            // it: it is already promoted, or not promoted yet, or the name is
            // in use.
            ConexusError::NotSkos
            | ConexusError::AlreadyPromoted
            | ConexusError::ConceptIdTaken(_)
            | ConexusError::ConceptIdFixed
            | ConexusError::LabelTaken(_) => StatusCode::CONFLICT,
            // The caller sent something the server will not hold: blank where a
            // word is needed, more text than the field takes, or a value in
            // the wrong form.
            ConexusError::Blank(_)
            | ConexusError::TooLong(_, _)
            | ConexusError::TooMany(_, _)
            | ConexusError::Invalid(_, _) => StatusCode::BAD_REQUEST,
            // Nothing is wrong with the request. This machine is not set up to
            // call a model yet, so the caller is told to go and set one up.
            ConexusError::NoProvider => StatusCode::CONFLICT,
            // We reached the model service and it failed. That is not this
            // server's fault, and a caller should not retry the same way.
            ConexusError::Provider(_) => StatusCode::BAD_GATEWAY,
            // An external dictionary source failed the same way.
            ConexusError::DictionarySource(_) => StatusCode::BAD_GATEWAY,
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
    /// For a taxonomy: the glossary it takes its terms from.
    pub glossary_id: Option<String>,
    /// For a taxonomy: one plain sentence that says the grouping rule.
    pub taxonomy_hierarchy_strategy: Option<String>,
    /// `internal` or `external`. Default internal.
    pub origin: Option<String>,
    pub author_id: Option<String>,
    pub source_url: Option<String>,
    pub source_publisher: Option<String>,
    pub source_reference: Option<String>,
}

#[derive(Deserialize)]
pub struct SystemPatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub long_description: Option<String>,
    pub supported_language: Option<String>,
    pub lifecycle_status_id: Option<String>,
    /// Only a taxonomy has one.
    pub taxonomy_hierarchy_strategy: Option<String>,
    pub origin: Option<String>,
    /// Blank clears the author link.
    pub author_id: Option<String>,
    pub source_url: Option<String>,
    pub source_publisher: Option<String>,
    pub source_reference: Option<String>,
}

#[derive(Deserialize)]
pub struct AuthorCreate {
    pub name: String,
    pub author_type: Option<String>,
    pub url: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
pub struct AuthorPatch {
    pub name: Option<String>,
    pub author_type: Option<String>,
    pub url: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
pub struct DictionaryLookupQuery {
    pub word: Option<String>,
    pub language: Option<String>,
    /// Needed for the personal connector so it knows which list to read.
    pub system_id: Option<String>,
}

#[derive(Deserialize)]
pub struct GlossaryConnectorsBody {
    pub connectors: Vec<String>,
}

#[derive(Deserialize)]
pub struct DictionaryImportBody {
    pub connector: String,
    pub word: String,
    pub language: Option<String>,
    /// Sense id from a prior lookup. When set, that one sense is imported.
    pub sense_id: Option<String>,
    /// Sense ordinal from a prior lookup. Used when sense_id is left out.
    pub ordinal: Option<u32>,
    /// For the personal connector: the definition text to store.
    pub definition: Option<String>,
    pub part_of_speech: Option<String>,
}

/// The body of a new term and of a change to a term are the same shapes the
/// library takes, so the two surfaces cannot drift apart.
pub type ItemCreate = NewTerm;
pub type ItemPatch = TermPatch;

/// Promote a list to the next knowledge type. `to` says which type. Today
/// there is one answer: `skos`.
#[derive(Deserialize)]
pub struct PromoteBody {
    pub to: String,
    #[serde(default)]
    pub namespace: String,
    #[serde(default)]
    pub prefix: String,
    /// A concept id for a term, in place of the one made from its word. The
    /// key is the id of the term.
    #[serde(default)]
    pub concept_ids: std::collections::BTreeMap<String, String>,
    /// True asks what the promotion would do. Nothing changes.
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Deserialize)]
pub struct ExportQuery {
    pub format: Option<String>,
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

#[derive(Deserialize)]
pub struct ItemQuery {
    pub word: Option<String>,
}

#[derive(Deserialize)]
pub struct RestoreBody {
    pub version_number: i64,
}

/* ---------- the extract tool ----------
   Set up which model this machine calls, read a document with it, and load what
   it found onto a glossary. The key stays in the local database and is never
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
/// The words of the tutorial in the editor. They are in a file of their own so
/// a person can rewrite them and change no code.
const TUTORIAL_MD: &str = include_str!("ui/tutorial.md");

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
        path: "/v1/search?q=tire",
        group: "Search",
        summary: "Find a text in every list that is not archived. Looks in the word, the other names and the definition. Best hits first.",
        body: "",
    },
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
        body: "{\n  \"name\": \"Workshop glossary\",\n  \"description\": \"The words the parts desk uses with customers.\",\n  \"type\": \"glossary\"\n}",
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
        summary: "Add a term. Body: word, definition, and optional lifecycle_status_id. On a SKOS list also optional concept_id, notation and alt_labels. With no concept_id, one is made from the word.",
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
        summary: "Change the word, the definition, or the status. On a SKOS list also the notation and alt_labels. The concept id cannot change.",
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
        path: "/v1/knowledge-based-systems/{id}/promote",
        group: "Knowledge systems",
        summary: "Promote a glossary to a SKOS list. Send dry_run true first: it changes nothing and answers with the concept id of every term and every problem that blocks the promotion. Body: to, namespace, prefix, and optional concept_ids and dry_run.",
        body: "{\n  \"to\": \"skos\",\n  \"namespace\": \"https://example.com/vocab/workshop/\",\n  \"prefix\": \"workshop\",\n  \"dry_run\": true\n}",
    },
    Endpoint {
        method: "POST",
        path: "/v1/knowledge-based-systems/{id}/archive",
        group: "Knowledge systems",
        summary: "Archive a list. The list keeps its terms and its history. Nothing is deleted. The answer is the list, with archived true.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/knowledge-based-systems/{id}/restore",
        group: "Knowledge systems",
        summary: "Restore an archived list. The answer is the list, with archived false.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/export?format=turtle",
        group: "Knowledge systems",
        summary: "A SKOS list as a SKOS file in Turtle.",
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
        path: "/v1/taxonomy-hierarchy-strategies",
        group: "Lookups",
        summary: "The ready-made taxonomy hierarchy strategies: a name and a sentence for each.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/taxonomy-hierarchy-strategies",
        group: "Lookups",
        summary: "Add a ready-made strategy to the list. Body: name and sentence.",
        body: "{\n  \"name\": \"By location\",\n  \"sentence\": \"Terms are grouped by the place where each thing is.\"\n}",
    },
    Endpoint {
        method: "PATCH",
        path: "/v1/taxonomy-hierarchy-strategies/{id}",
        group: "Lookups",
        summary: "Change a ready-made strategy. Body: name and sentence.",
        body: "{\n  \"name\": \"By place\",\n  \"sentence\": \"Terms are grouped by the place where each thing is.\"\n}",
    },
    Endpoint {
        method: "DELETE",
        path: "/v1/taxonomy-hierarchy-strategies/{id}",
        group: "Lookups",
        summary: "Take a ready-made strategy off the list. A taxonomy that uses its sentence keeps the sentence.",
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
    Endpoint {
        method: "GET",
        path: "/v1/authors",
        group: "Authors",
        summary: "Every author, name order.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/authors",
        group: "Authors",
        summary: "Make an author. Body: name, and optional author_type, url, notes.",
        body: "{\n  \"name\": \"ISO\",\n  \"author_type\": \"standards-body\",\n  \"url\": \"https://www.iso.org/\"\n}",
    },
    Endpoint {
        method: "GET",
        path: "/v1/authors/{id}",
        group: "Authors",
        summary: "One author.",
        body: "",
    },
    Endpoint {
        method: "PATCH",
        path: "/v1/authors/{id}",
        group: "Authors",
        summary: "Change the name, type, url, or notes of an author.",
        body: "{\n  \"notes\": \"Publishes terminology standards.\"\n}",
    },
    Endpoint {
        method: "DELETE",
        path: "/v1/authors/{id}",
        group: "Authors",
        summary: "Delete an author. Lists that pointed at it keep their other fields.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/dictionary/connectors",
        group: "Dictionary",
        summary: "Every dictionary connector, with license and whether it is available.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/dictionary/connectors/{id}/lookup?word=tire&language=en",
        group: "Dictionary",
        summary: "Look up a word through one connector. Add system_id for the personal connector.",
        body: "",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/dictionary/connectors",
        group: "Dictionary",
        summary: "Which dictionary connectors this list uses.",
        body: "",
    },
    Endpoint {
        method: "PUT",
        path: "/v1/knowledge-based-systems/{id}/dictionary/connectors",
        group: "Dictionary",
        summary: "Set which dictionary connectors this list uses. Body: connectors.",
        body: "{\n  \"connectors\": [\"personal\", \"wiktionary\"]\n}",
    },
    Endpoint {
        method: "GET",
        path: "/v1/knowledge-based-systems/{id}/dictionary/entries?word=tire",
        group: "Dictionary",
        summary: "Stored dictionary entries on this list. Add word to filter.",
        body: "",
    },
    Endpoint {
        method: "POST",
        path: "/v1/knowledge-based-systems/{id}/dictionary/import",
        group: "Dictionary",
        summary: "Import one definition into the list. Body: connector, word, and sense_id or ordinal, or definition for personal.",
        body: "{\n  \"connector\": \"wiktionary\",\n  \"word\": \"tire\",\n  \"language\": \"en\",\n  \"ordinal\": 1\n}",
    },
];

pub fn router(state: AppState) -> Router {
    let mut router = Router::new()
        .route("/", get(editor))
        .route("/logo.png", get(logo))
        .route("/tutorial.md", get(tutorial_words))
        .route("/favicon.svg", get(favicon_svg))
        .route("/favicon.ico", get(favicon_ico))
        .route("/favicon-32.png", get(favicon_png))
        .route("/apple-touch-icon.png", get(apple_touch))
        .route("/v1/lifecycle-statuses", get(list_lifecycle_statuses))
        .route(
            "/v1/taxonomy-hierarchy-strategies",
            get(list_strategy_choices).post(add_strategy_choice),
        )
        .route(
            "/v1/taxonomy-hierarchy-strategies/{choice_id}",
            axum::routing::patch(patch_strategy_choice).delete(delete_strategy_choice),
        )
        // What the server will hold, and what it answers. The editor reads
        // both at start up so it can stop bad input early and show the API.
        .route("/v1/limits", get(limits))
        .route("/v1/endpoints", get(list_endpoints))
        .route("/v1/openapi.yaml", get(openapi))
        // One search over every list, not one list at a time.
        .route("/v1/search", get(search_items))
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
        // The step up from a glossary to a SKOS list, and the
        // SKOS file a SKOS list can be read as.
        .route(
            "/v1/knowledge-based-systems/{system_id}/promote",
            post(promote_system),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/export",
            get(export_system),
        )
        // Put a list away without deleting it, and bring it back.
        .route(
            "/v1/knowledge-based-systems/{system_id}/archive",
            post(archive_system),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/restore",
            post(restore_system),
        )
        // Authors of glossaries, and dictionary connectors for definitions.
        .route("/v1/authors", get(list_authors).post(create_author))
        .route(
            "/v1/authors/{author_id}",
            get(get_author).patch(patch_author).delete(delete_author),
        )
        .route("/v1/dictionary/connectors", get(list_dictionary_connectors))
        .route(
            "/v1/dictionary/connectors/{connector_id}/lookup",
            get(lookup_dictionary_connector),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/dictionary/connectors",
            get(list_system_dictionary_connectors).put(put_system_dictionary_connectors),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/dictionary/entries",
            get(list_system_dictionary_entries),
        )
        .route(
            "/v1/knowledge-based-systems/{system_id}/dictionary/import",
            post(import_dictionary_entry),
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
        .route("/terms", get(editor))
        .route("/terms/{word}", get(editor))
        .route("/tools", get(editor))
        .route("/tools/{tool}", get(editor))
        .route("/k/{system_id}/import", get(editor))
        .route("/k/{system_id}/dictionary", get(editor))
        // The first names for the documentation. Kept so old links work.
        .route("/help", get(editor))
        .route("/api", get(editor))
        .route("/r", get(editor))
        .route("/r/{report_id}", get(editor))
        .route("/k/{system_id}", get(editor))
        .route("/k/{system_id}/t/{term_id}", get(editor))
        .route("/k/{system_id}/about", get(editor))
        .route("/k/{system_id}/r/{report_id}", get(editor))
        .route("/reports", get(editor))
        .route("/reports/{report_id}", get(editor));

    // The address of a list starts with the type of the list:
    // /taxonomies/<list>, /taxonomies/<list>/terms/<term>, and so on.
    for kind in ["glossaries", "taxonomies", "thesauri", "skos", "ontologies"] {
        router = router
            .route(&format!("/{kind}/{{system_id}}"), get(editor))
            .route(&format!("/{kind}/{{system_id}}/terms/{{term_id}}"), get(editor))
            .route(&format!("/{kind}/{{system_id}}/about"), get(editor))
            .route(&format!("/{kind}/{{system_id}}/import"), get(editor))
            .route(&format!("/{kind}/{{system_id}}/dictionary"), get(editor))
            .route(&format!("/{kind}/{{system_id}}/reports/{{report_id}}"), get(editor));
    }
    router.with_state(state)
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
        "strategy": crate::models::LIMIT_STRATEGY,
        "word": LIMIT_WORD,
        "definition": LIMIT_DEFINITION,
        "namespace": LIMIT_NAMESPACE,
        "prefix": LIMIT_PREFIX,
        "concept_id": LIMIT_CONCEPT_ID,
        "notation": LIMIT_NOTATION,
        "alt_label": LIMIT_ALT_LABEL,
        "alt_labels": LIMIT_ALT_LABELS,
        "user": LIMIT_USER,
        "document": LIMIT_DOCUMENT,
        "base_url": LIMIT_BASE_URL,
        "model": LIMIT_MODEL,
        "api_key": LIMIT_API_KEY,
        "author_name": LIMIT_AUTHOR_NAME,
        "author_notes": LIMIT_AUTHOR_NOTES,
        "source_url": LIMIT_SOURCE_URL,
        "source_publisher": LIMIT_SOURCE_PUBLISHER,
        "source_reference": LIMIT_SOURCE_REFERENCE,
    }))
}

async fn list_endpoints() -> impl IntoResponse {
    Json(ENDPOINTS)
}

/// The words of the tutorial. A build made from source for development reads
/// the file each time, so a change to the words shows after the page is loaded
/// again, with no new build. Every other build sends the words it was built
/// with.
async fn tutorial_words() -> impl IntoResponse {
    #[cfg(debug_assertions)]
    let words = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui/tutorial.md"))
        .unwrap_or_else(|_| TUTORIAL_MD.to_string());
    #[cfg(not(debug_assertions))]
    let words = TUTORIAL_MD.to_string();
    ([(header::CONTENT_TYPE, "text/markdown; charset=utf-8")], words)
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

#[derive(Deserialize)]
pub struct StrategyChoiceCreate {
    pub name: String,
    pub sentence: String,
}

async fn list_strategy_choices(
    State(state): State<AppState>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.list_strategy_choices()?))
}

async fn add_strategy_choice(
    State(state): State<AppState>,
    Json(body): Json<StrategyChoiceCreate>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let choice = db.add_strategy_choice(&body.name, &body.sentence)?;
    Ok((StatusCode::CREATED, Json(choice)))
}

async fn patch_strategy_choice(
    State(state): State<AppState>,
    Path(choice_id): Path<String>,
    Json(body): Json<StrategyChoiceCreate>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.update_strategy_choice(&choice_id, &body.name, &body.sentence)?))
}

async fn delete_strategy_choice(
    State(state): State<AppState>,
    Path(choice_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.delete_strategy_choice(&choice_id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_systems(State(state): State<AppState>) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.list_systems()?))
}

async fn create_system(
    State(state): State<AppState>,
    caller: Caller,
    Json(body): Json<SystemCreate>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    if body.system_type == crate::models::TYPE_TAXONOMY {
        let system = db.create_taxonomy(
            &body.name,
            body.description.as_deref().unwrap_or(""),
            body.glossary_id.as_deref().unwrap_or(""),
            body.taxonomy_hierarchy_strategy.as_deref().unwrap_or(""),
            body.lifecycle_status_id
                .as_deref()
                .unwrap_or(LIFECYCLE_DRAFT_ID),
            caller.as_deref(),
        )?;
        return Ok((StatusCode::CREATED, Json(system)));
    }
    let mut system = db.create_system(
        &body.name,
        body.description.as_deref().unwrap_or(""),
        &body.system_type,
        body.supported_language.as_deref().unwrap_or("en"),
        body.lifecycle_status_id
            .as_deref()
            .unwrap_or(LIFECYCLE_DRAFT_ID),
        caller.as_deref(),
    )?;
    if body.origin.is_some()
        || body.author_id.is_some()
        || body.source_url.is_some()
        || body.source_publisher.is_some()
        || body.source_reference.is_some()
    {
        system = db.update_system_details(
            &system.id,
            None,
            None,
            None,
            None,
            None,
            body.origin.as_deref(),
            body.author_id.as_deref(),
            body.source_url.as_deref(),
            body.source_publisher.as_deref(),
            body.source_reference.as_deref(),
            caller.as_deref(),
        )?;
    }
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
    caller: Caller,
    Json(body): Json<SystemPatch>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    if let Some(strategy) = body.taxonomy_hierarchy_strategy.as_deref() {
        db.set_hierarchy_strategy(&system_id, strategy, caller.as_deref())?;
    }
    Ok(Json(db.update_system_details(
        &system_id,
        body.name.as_deref(),
        body.description.as_deref(),
        body.long_description.as_deref(),
        body.supported_language.as_deref(),
        body.lifecycle_status_id.as_deref(),
        body.origin.as_deref(),
        body.author_id.as_deref(),
        body.source_url.as_deref(),
        body.source_publisher.as_deref(),
        body.source_reference.as_deref(),
        caller.as_deref(),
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

async fn search_items(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.search_terms(query.q.as_deref().unwrap_or(""))?))
}

async fn create_item(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    caller: Caller,
    Json(body): Json<ItemCreate>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let term = db.create_term_with(&system_id, &body, caller.as_deref())?;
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
    caller: Caller,
    Json(body): Json<ItemPatch>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.update_term_with(
        &system_id,
        &item_id,
        &body,
        caller.as_deref(),
    )?))
}

async fn delete_item(
    State(state): State<AppState>,
    Path((system_id, item_id)): Path<(String, String)>,
    caller: Caller,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.delete_term(&system_id, &item_id, caller.as_deref())?;
    Ok(StatusCode::NO_CONTENT)
}

/* ---------- promotion and export ---------- */

/// Promote a glossary to a SKOS list, or say what that would do.
///
/// A dry run answers 200 with the preview, problems and all, and changes
/// nothing. A real promotion answers 200 with the promoted list. It answers
/// 409 when the list is already promoted, and 409 with the preview when a
/// problem blocks it.
async fn promote_system(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    caller: Caller,
    Json(body): Json<PromoteBody>,
) -> Result<Response, ConexusError> {
    let db = state.db.lock().expect("db lock");
    // An unknown list is not found, whatever else the body says.
    db.get_system(&system_id)?;
    // The old id of the type, controlled-vocabulary, is still accepted.
    if crate::models::current_type_id(&body.to) != TYPE_SKOS {
        return Err(ConexusError::Invalid(
            "to",
            format!("a list can be promoted to {TYPE_SKOS} and to nothing else yet"),
        ));
    }
    let request = PromotionRequest {
        namespace: body.namespace,
        prefix: body.prefix,
        concept_ids: body.concept_ids,
    };
    if body.dry_run {
        return Ok(Json(db.preview_promotion(&system_id, &request)?).into_response());
    }
    let system = db.promote_to_skos(&system_id, &request, caller.as_deref())?;
    Ok(Json(system).into_response())
}

/// Put a list away. It keeps its terms and its history, and `restore` brings
/// it back.
async fn archive_system(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    caller: Caller,
) -> Result<Json<crate::models::KnowledgeBasedSystem>, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.set_system_archived(&system_id, true, caller.as_deref())?))
}

/// Bring an archived list back.
async fn restore_system(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    caller: Caller,
) -> Result<Json<crate::models::KnowledgeBasedSystem>, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.set_system_archived(&system_id, false, caller.as_deref())?))
}

/// A SKOS list as a file. Turtle is the one format, and it is
/// what you get when no format is named.
async fn export_system(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    Query(query): Query<ExportQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.get_system(&system_id)?;
    match query.format.as_deref() {
        None | Some("turtle") | Some("ttl") => {}
        Some(other) => {
            return Err(ConexusError::Invalid(
                "format",
                format!("there is no {other} export. The one format is turtle"),
            ))
        }
    }
    Ok((
        [(header::CONTENT_TYPE, "text/turtle; charset=utf-8")],
        db.export_turtle(&system_id)?,
    ))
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
    caller: Caller,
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
                    caller.as_deref(),
                )
                .map(|_| false),
            None => db
                .create_term(
                    &system_id,
                    &term.word,
                    &term.definition,
                    LIFECYCLE_DRAFT_ID,
                    caller.as_deref(),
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
    caller: Caller,
    Json(body): Json<RestoreBody>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.restore_version(&object_id, body.version_number, caller.as_deref())?;
    Ok(StatusCode::NO_CONTENT)
}

/* ---------- authors ---------- */

async fn list_authors(State(state): State<AppState>) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.list_authors()?))
}

async fn create_author(
    State(state): State<AppState>,
    caller: Caller,
    Json(body): Json<AuthorCreate>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    let author = db.create_author(
        &body.name,
        body.author_type.as_deref().unwrap_or(crate::models::AUTHOR_PERSON),
        body.url.as_deref(),
        body.notes.as_deref().unwrap_or(""),
        caller.as_deref(),
    )?;
    Ok((StatusCode::CREATED, Json(author)))
}

async fn get_author(
    State(state): State<AppState>,
    Path(author_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.get_author(&author_id)?))
}

async fn patch_author(
    State(state): State<AppState>,
    Path(author_id): Path<String>,
    caller: Caller,
    Json(body): Json<AuthorPatch>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.update_author(
        &author_id,
        body.name.as_deref(),
        body.author_type.as_deref(),
        body.url.as_deref(),
        body.notes.as_deref(),
        caller.as_deref(),
    )?))
}

async fn delete_author(
    State(state): State<AppState>,
    Path(author_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    db.delete_author(&author_id)?;
    Ok(StatusCode::NO_CONTENT)
}

/* ---------- dictionary connectors ---------- */

async fn list_dictionary_connectors() -> impl IntoResponse {
    let connectors: Vec<_> = crate::dictionary::CONNECTORS
        .iter()
        .map(|info| {
            serde_json::json!({
                "id": info.id,
                "label": info.label,
                "license": info.license,
                "archivable": info.archivable,
                "available": info.available,
            })
        })
        .collect();
    Json(connectors)
}

async fn lookup_dictionary_connector(
    State(state): State<AppState>,
    Path(connector_id): Path<String>,
    Query(query): Query<DictionaryLookupQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    let word = query
        .word
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(ConexusError::Blank("word"))?
        .to_string();
    let language = query
        .language
        .as_deref()
        .unwrap_or("en")
        .to_string();
    let entries = if connector_id == crate::dictionary::CONNECTOR_PERSONAL {
        let db = state.db.lock().expect("db lock");
        db.lookup_dictionary(query.system_id.as_deref(), &connector_id, &word, &language)?
    } else {
        // Do not hold the database lock while the connector talks to the network.
        let connector_id = connector_id.clone();
        tokio::task::spawn_blocking(move || {
            let connector = crate::dictionary::open_connector(&connector_id)?;
            connector.lookup(&word, &language)
        })
        .await
        .map_err(|err| ConexusError::DictionarySource(err.to_string()))??
    };
    Ok(Json(entries))
}

async fn list_system_dictionary_connectors(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.list_glossary_connectors(&system_id)?))
}

async fn put_system_dictionary_connectors(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    Json(body): Json<GlossaryConnectorsBody>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.set_glossary_connectors(&system_id, &body.connectors)?))
}

async fn list_system_dictionary_entries(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    Query(query): Query<DictionaryLookupQuery>,
) -> Result<impl IntoResponse, ConexusError> {
    let db = state.db.lock().expect("db lock");
    Ok(Json(db.list_dictionary_entries(
        &system_id,
        query.word.as_deref(),
    )?))
}

async fn import_dictionary_entry(
    State(state): State<AppState>,
    Path(system_id): Path<String>,
    caller: Caller,
    Json(body): Json<DictionaryImportBody>,
) -> Result<impl IntoResponse, ConexusError> {
    let language = body.language.as_deref().unwrap_or("en").to_string();
    let (term, stored) = if body.connector == crate::dictionary::CONNECTOR_PERSONAL {
        let definition = body
            .definition
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(ConexusError::Blank("definition"))?
            .to_string();
        let db = state.db.lock().expect("db lock");
        db.add_personal_definition(
            &system_id,
            &body.word,
            &definition,
            body.part_of_speech.as_deref(),
            body.ordinal.unwrap_or(1),
            caller.as_deref(),
        )?
    } else {
        let connector_id = body.connector.clone();
        let word = body.word.clone();
        let entries = tokio::task::spawn_blocking(move || {
            let connector = crate::dictionary::open_connector(&connector_id)?;
            connector.lookup(&word, &language)
        })
        .await
        .map_err(|err| ConexusError::DictionarySource(err.to_string()))??;
        let entry = if let Some(sense_id) = body
            .sense_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            entries
                .into_iter()
                .find(|entry| entry.sense.id == sense_id)
                .ok_or(ConexusError::NotFound)?
        } else if let Some(ordinal) = body.ordinal {
            entries
                .into_iter()
                .find(|entry| entry.sense.ordinal == ordinal)
                .ok_or(ConexusError::NotFound)?
        } else {
            entries.into_iter().next().ok_or(ConexusError::NotFound)?
        };
        let db = state.db.lock().expect("db lock");
        db.import_dictionary_entry(&system_id, &body.connector, &entry, caller.as_deref())?
    };
    Ok(Json(serde_json::json!({
        "term": term,
        "entry": stored,
    })))
}
