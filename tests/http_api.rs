use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use conexus::http::{router, AppState};
use conexus::Conexus;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn body_json(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn http_crud_and_lookup() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("t.sqlite")).unwrap();
    db.seed_lookups().unwrap();
    let app = router(AppState {
        db: Arc::new(Mutex::new(db)),
        project_name: "Test".into(),
    });

    let created = app
        .clone()
        .oneshot(
            Request::post("/v1/knowledge-based-systems")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"name":"Glossary","type":"terms-list"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let system = body_json(created).await;
    let system_id = system["id"].as_str().unwrap().to_string();

    for (word, def) in [
        ("Car", "A road vehicle with four wheels that carries people."),
        ("Engine", "The machine that makes a car move."),
        ("Tire", "The rubber covering on a wheel that meets the road."),
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::post(format!("/v1/knowledge-based-systems/{system_id}/items"))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({"word": word, "definition": def}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
    }

    let lookup = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/v1/knowledge-based-systems/{system_id}/items?word=Car"
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(lookup.status(), StatusCode::OK);
    let found = body_json(lookup).await;
    assert_eq!(found[0]["word"], "Car");

    let missing = app
        .clone()
        .oneshot(
            Request::get("/v1/knowledge-based-systems/no-such")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    let other = app
        .clone()
        .oneshot(
            Request::post("/v1/knowledge-based-systems")
                .header("content-type", "application/json")
                .body(Body::from(json!({"name":"Tax","type":"taxonomy"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let other_id = body_json(other).await["id"].as_str().unwrap().to_string();
    let conflict = app
        .clone()
        .oneshot(
            Request::post(format!("/v1/knowledge-based-systems/{other_id}/items"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"word":"Car","definition":"no"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn ffi_lookup_matches_library() {
    use std::ffi::{CStr, CString};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ffi.sqlite");
    let c_path = CString::new(path.to_str().unwrap()).unwrap();
    let handle = conexus::ffi::conexus_open(c_path.as_ptr());
    assert!(!handle.is_null());
    let name = CString::new("Glossary").unwrap();
    let system_id_ptr = conexus::ffi::conexus_create_terms_list(handle, name.as_ptr());
    assert!(!system_id_ptr.is_null());
    let system_id = unsafe { CStr::from_ptr(system_id_ptr) }
        .to_str()
        .unwrap()
        .to_string();
    let word = CString::new("Car").unwrap();
    let def = CString::new("A road vehicle.").unwrap();
    let sid = CString::new(system_id.as_str()).unwrap();
    let term_id = conexus::ffi::conexus_create_term(handle, sid.as_ptr(), word.as_ptr(), def.as_ptr());
    assert!(!term_id.is_null());
    let looked = conexus::ffi::conexus_lookup(handle, sid.as_ptr(), word.as_ptr());
    assert!(!looked.is_null());
    let text = unsafe { CStr::from_ptr(looked) }.to_str().unwrap();
    assert_eq!(text, "A road vehicle.");
    conexus::ffi::conexus_string_free(system_id_ptr);
    conexus::ffi::conexus_string_free(term_id);
    conexus::ffi::conexus_string_free(looked);
    conexus::ffi::conexus_free(handle);
}

#[tokio::test]
async fn http_serves_versions_and_editor_deep_links() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("v.sqlite")).unwrap();
    db.seed_lookups().unwrap();
    let app = router(AppState {
        db: Arc::new(Mutex::new(db)),
        project_name: "Test".into(),
    });

    let created = app
        .clone()
        .oneshot(
            Request::post("/v1/knowledge-based-systems")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"name":"Glossary","type":"terms-list"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let system_id = body_json(created).await["id"].as_str().unwrap().to_string();

    let term = app
        .clone()
        .oneshot(
            Request::post(format!("/v1/knowledge-based-systems/{system_id}/items"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"word":"Car","definition":"First."}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let term_id = body_json(term).await["id"].as_str().unwrap().to_string();

    app.clone()
        .oneshot(
            Request::patch(format!(
                "/v1/knowledge-based-systems/{system_id}/items/{term_id}"
            ))
            .header("content-type", "application/json")
            .header("x-conexus-user", "Terry MacGregor")
            .body(Body::from(json!({"definition":"Second."}).to_string()))
            .unwrap(),
        )
        .await
        .unwrap();

    let versions = app
        .clone()
        .oneshot(
            Request::get(format!("/v1/objects/{term_id}/versions"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(versions.status(), StatusCode::OK);
    let rows = body_json(versions).await;
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["version_number"], 1);
    assert_eq!(rows[1]["version_number"], 2);
    assert!(rows[1]["state_json"].as_str().unwrap().contains("Second."));
    // The header says who made the change, and it is kept on that version.
    assert_eq!(rows[1]["user_id"], "Terry MacGregor");
    // A caller that says nothing is stored as unknown, not blamed on somebody.
    assert!(rows[0]["user_id"].is_null());
    // Stored times are UTC, so a reader can show them in any time zone.
    let stamp = rows[0]["changed_at"].as_str().unwrap();
    assert!(
        stamp.ends_with("+00:00") || stamp.ends_with('Z'),
        "changed_at should be UTC, got {stamp}"
    );

    // Editor deep links serve the page, and the API keeps its own paths.
    for path in [
        "/",
        "/help",
        &format!("/k/{system_id}"),
        &format!("/k/{system_id}/t/{term_id}"),
    ] {
        let page = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(page.status(), StatusCode::OK, "deep link {path}");
    }
    let logo = app
        .clone()
        .oneshot(Request::get("/logo.png").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(logo.status(), StatusCode::OK);
    let systems = app
        .oneshot(
            Request::get("/v1/knowledge-based-systems")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(systems.status(), StatusCode::OK);
}

async fn body_text(response: axum::response::Response) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// Reports are listed by the server, drawn either as a whole page or as a bare
/// body for the editor panel, and reachable at an address you can paste.
#[tokio::test]
async fn http_lists_and_draws_reports() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("r.sqlite")).unwrap();
    db.seed_lookups().unwrap();
    let app = router(AppState {
        db: Arc::new(Mutex::new(db)),
        project_name: "Test".into(),
    });

    let created = app
        .clone()
        .oneshot(
            Request::post("/v1/knowledge-based-systems")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"name":"Glossary","type":"terms-list"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let system_id = body_json(created).await["id"].as_str().unwrap().to_string();

    app.clone()
        .oneshot(
            Request::post(format!("/v1/knowledge-based-systems/{system_id}/items"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"word":"Tire","definition":"Rubber on a wheel."}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    // The server says what it can draw.
    let listed = app
        .clone()
        .oneshot(Request::get("/v1/reports").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(listed.status(), StatusCode::OK);
    let reports = body_json(listed).await;
    let reports = reports.as_array().unwrap().clone();
    assert!(reports.iter().any(|r| r["id"] == "overview" && r["scope"] == "project"));
    assert!(reports.iter().any(|r| r["id"] == "terms" && r["scope"] == "system"));

    // A whole page for a browser tab.
    let page = app
        .clone()
        .oneshot(
            Request::get("/v1/reports/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK);
    let page = body_text(page).await;
    assert!(page.starts_with("<!DOCTYPE html>"));
    assert!(page.contains("Glossary"));

    // The same report as a bare body for the editor panel.
    let fragment = app
        .clone()
        .oneshot(
            Request::get("/v1/reports/overview?fragment=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let fragment = body_text(fragment).await;
    assert!(!fragment.contains("<!DOCTYPE html>"));
    assert!(fragment.contains("Glossary"));

    // A report about one knowledge system.
    let terms = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/v1/knowledge-based-systems/{system_id}/reports/terms?fragment=1"
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert!(body_text(terms).await.contains("Tire"));

    // The first name for that report still works.
    let old = app
        .clone()
        .oneshot(
            Request::get(format!("/v1/knowledge-based-systems/{system_id}/report"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(old.status(), StatusCode::OK);

    // A report nobody wrote is a plain not found.
    let missing = app
        .clone()
        .oneshot(Request::get("/v1/reports/nope").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    // Report addresses serve the editor, so a pasted link opens in the app.
    for path in [
        "/r",
        "/r/overview",
        &format!("/k/{system_id}/r/terms"),
        &format!("/k/{system_id}/about"),
    ] {
        let served = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(served.status(), StatusCode::OK, "deep link {path}");
    }
}

/// The server is the one place the size of a field is decided. It says what the
/// limits are, and it turns down anything longer instead of storing a page of
/// pasted text that no screen can show.
#[tokio::test]
async fn http_states_and_holds_field_limits() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("l.sqlite")).unwrap();
    db.seed_lookups().unwrap();
    let app = router(AppState {
        db: Arc::new(Mutex::new(db)),
        project_name: "Test".into(),
    });

    let limits = app
        .clone()
        .oneshot(Request::get("/v1/limits").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let limits = body_json(limits).await;
    let name_limit = limits["name"].as_u64().unwrap() as usize;
    assert!(name_limit > 0);
    assert!(limits["definition"].as_u64().unwrap() > limits["word"].as_u64().unwrap());

    // A name longer than the limit is turned down, and says why.
    let long = "x".repeat(name_limit + 1);
    let refused = app
        .clone()
        .oneshot(
            Request::post("/v1/knowledge-based-systems")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"name": long, "type": "terms-list"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    assert!(body_json(refused).await["error"]
        .as_str()
        .unwrap()
        .contains("longer than"));

    // A blank name is turned down too.
    let blank = app
        .clone()
        .oneshot(
            Request::post("/v1/knowledge-based-systems")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"name": "   ", "type": "terms-list"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(blank.status(), StatusCode::BAD_REQUEST);

    // A name inside the limit is kept, along with what the list is for.
    let created = app
        .clone()
        .oneshot(
            Request::post("/v1/knowledge-based-systems")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "name": "Glossary",
                        "description": "The words the workshop agreed on.",
                        "type": "terms-list"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let system = body_json(created).await;
    assert_eq!(system["description"], "The words the workshop agreed on.");
    let system_id = system["id"].as_str().unwrap().to_string();

    // The description can be changed on its own.
    let patched = app
        .clone()
        .oneshot(
            Request::patch(format!("/v1/knowledge-based-systems/{system_id}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"description": "Used by the parts desk."}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let patched = body_json(patched).await;
    assert_eq!(patched["description"], "Used by the parts desk.");
    assert_eq!(patched["knowledge_based_system_name"], "Glossary");

    // The long description takes a page of text and is versioned with a name.
    let long = "The workshop agreed these words in 2026. ".repeat(60);
    let saved = app
        .clone()
        .oneshot(
            Request::patch(format!("/v1/knowledge-based-systems/{system_id}"))
                .header("content-type", "application/json")
                .header("x-conexus-user", "Terry MacGregor")
                .body(Body::from(json!({"long_description": long}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(body_json(saved).await["long_description"], long);
    assert!(limits["long_description"].as_u64().unwrap() > 10_000);

    let versions = app
        .clone()
        .oneshot(
            Request::get(format!("/v1/objects/{system_id}/versions"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let versions = body_json(versions).await;
    let versions = versions.as_array().unwrap().clone();
    let newest = versions.last().unwrap();
    assert_eq!(newest["user_id"], "Terry MacGregor");
    assert!(newest["state_json"]
        .as_str()
        .unwrap()
        .contains("The workshop agreed these words"));

    // A term longer than the limit is turned down as well.
    let word_limit = limits["word"].as_u64().unwrap() as usize;
    let refused = app
        .clone()
        .oneshot(
            Request::post(format!("/v1/knowledge-based-systems/{system_id}/items"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"word": "y".repeat(word_limit + 1), "definition": "Fine."}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);

    // The API page reads this list, so every route is described in one place.
    let endpoints = app
        .clone()
        .oneshot(Request::get("/v1/endpoints").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let endpoints = body_json(endpoints).await;
    let endpoints = endpoints.as_array().unwrap().clone();
    assert!(endpoints.len() > 10);
    assert!(endpoints
        .iter()
        .all(|e| !e["summary"].as_str().unwrap().is_empty()));

    // Every documentation address serves the editor, old names included.
    for path in ["/docs", "/docs/api", "/docs/terms-list", "/help", "/api"] {
        let page = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(page.status(), StatusCode::OK, "documentation link {path}");
    }
}

/// The extract tool, end to end, without ever calling a model service. The
/// plain reading pass runs on its own, marks what it found against a real list,
/// and the import writes only what the caller ticked.
#[tokio::test]
async fn extract_reads_a_document_and_imports_what_was_picked() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("t.sqlite")).unwrap();
    db.seed_lookups().unwrap();
    let app = router(AppState {
        db: Arc::new(Mutex::new(db)),
        project_name: "Test".into(),
    });

    let created = app
        .clone()
        .oneshot(
            Request::post("/v1/knowledge-based-systems")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"name":"Workshop","type":"terms-list"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let system_id = body_json(created).await["id"].as_str().unwrap().to_string();

    // One word the list already has, word for word.
    app.clone()
        .oneshot(
            Request::post(format!("/v1/knowledge-based-systems/{system_id}/items"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "word": "Tire",
                        "definition": "The rubber covering on a wheel that meets the road."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    let document = "\
# Workshop handbook

## Engine
The machine that makes a car move.

Tire: The rubber covering on a wheel that meets the road.

Car: A road vehicle with four wheels that carries people.

| Term | Meaning |
|---|---|
| Hoist | The machine that lifts a car off the floor. |

There is one rule on the shop floor at all times: wear your boots.
";

    let read = app
        .clone()
        .oneshot(
            Request::post("/v1/tools/extract")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "text": document,
                        "filename": "handbook.md",
                        "system_id": system_id,
                        "use_model": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read.status(), StatusCode::OK);
    let read = body_json(read).await;

    let by_word = |word: &str| -> Value {
        read["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["word"] == word)
            .unwrap_or_else(|| panic!("{word} was not found"))
            .clone()
    };

    assert_eq!(by_word("Engine")["status"], "new");
    assert_eq!(by_word("Car")["status"], "new");
    assert_eq!(by_word("Hoist")["status"], "new");
    // Already on the list, saying exactly the same thing.
    assert_eq!(by_word("Tire")["status"], "same");
    // A sentence with a colon in it is not a definition.
    assert!(read["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .all(|c| c["word"] != "There is one rule on the shop floor at all times"));
    // Nothing was written by reading.
    assert_eq!(read["counts"]["from_model"], 0);
    assert_eq!(read["model_used"], false);

    // Put two of them on. New words land as drafts, and only what was asked for
    // is written.
    let imported = app
        .clone()
        .oneshot(
            Request::post(format!("/v1/knowledge-based-systems/{system_id}/import"))
                .header("content-type", "application/json")
                .header("x-conexus-user", "tester")
                .body(Body::from(
                    json!({"terms": [
                        { "word": "Engine", "definition": "The machine that makes a car move." },
                        { "word": "Car", "definition": "A road vehicle with four wheels that carries people." }
                    ]})
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(imported.status(), StatusCode::OK);
    let imported = body_json(imported).await;
    assert_eq!(imported["added"], 2);
    assert_eq!(imported["updated"], 0);
    assert!(imported["failed"].as_array().unwrap().is_empty());

    let items = app
        .clone()
        .oneshot(
            Request::get(format!("/v1/knowledge-based-systems/{system_id}/items"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let items = body_json(items).await;
    let items = items.as_array().unwrap();
    assert_eq!(items.len(), 3, "Hoist was not ticked, so it must not be there");
    let engine = items.iter().find(|t| t["word"] == "Engine").unwrap();
    assert_eq!(
        engine["lifecycle_status_id"],
        conexus::LIFECYCLE_DRAFT_ID,
        "a word out of a document goes on as a draft"
    );
}

/// The key is stored on the machine and never comes back out over HTTP.
#[tokio::test]
async fn the_model_key_never_leaves_the_machine() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("t.sqlite")).unwrap();
    db.seed_lookups().unwrap();
    let app = router(AppState {
        db: Arc::new(Mutex::new(db)),
        project_name: "Test".into(),
    });

    let empty = app
        .clone()
        .oneshot(
            Request::get("/v1/tools/extract/config")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let empty = body_json(empty).await;
    assert_eq!(empty["configured"], false);
    assert_eq!(empty["provider"], "xai");

    let set = app
        .clone()
        .oneshot(
            Request::put("/v1/tools/extract/config")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"model":"grok-4","api_key":"xai-secret-value-4f2a"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let set = body_json(set).await;
    assert_eq!(set["configured"], true);
    assert_eq!(set["model"], "grok-4");
    assert_eq!(set["key_hint"], "ends 4f2a");
    assert!(
        !set.to_string().contains("xai-secret-value"),
        "the key must never be sent back"
    );

    // A call with no key field keeps the key already stored.
    let kept = app
        .clone()
        .oneshot(
            Request::put("/v1/tools/extract/config")
                .header("content-type", "application/json")
                .body(Body::from(json!({"model":"grok-4-fast"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let kept = body_json(kept).await;
    assert_eq!(kept["configured"], true);
    assert_eq!(kept["model"], "grok-4-fast");

    let gone = app
        .clone()
        .oneshot(
            Request::delete("/v1/tools/extract/config")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(body_json(gone).await["configured"], false);

    // With no key set up, asking for a model list says so plainly rather than
    // reaching out to nowhere.
    let asked = app
        .clone()
        .oneshot(
            Request::get("/v1/tools/extract/models")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(asked.status(), StatusCode::CONFLICT);

    // The reading pass still works with no model, and says why there is no more.
    let read = app
        .clone()
        .oneshot(
            Request::post("/v1/tools/extract")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"text":"Hoist: The machine that lifts a car off the floor."})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read.status(), StatusCode::OK);
    let read = body_json(read).await;
    assert_eq!(read["counts"]["total"], 1);
    assert_eq!(read["model_used"], false);
    assert!(read["model_error"].as_str().unwrap().contains("no model"));

    // The editor pages for the tool are served.
    for path in ["/tools", "/tools/extract", "/tools/setup"] {
        let page = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(page.status(), StatusCode::OK, "tool page {path}");
    }
}
