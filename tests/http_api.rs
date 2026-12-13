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
                    json!({"name":"Glossary","type":"glossary"}).to_string(),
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
                .body(Body::from(json!({"name":"Onto","type":"ontology"}).to_string()))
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
    let system_id_ptr = conexus::ffi::conexus_create_glossary(handle, name.as_ptr());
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
                    json!({"name":"Glossary","type":"glossary"}).to_string(),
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
    // The words of the tutorial come from a file of their own, and every step
    // the editor shows has a card in it.
    let words = app
        .clone()
        .oneshot(Request::get("/tutorial.md").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(words.status(), StatusCode::OK);
    let words = axum::body::to_bytes(words.into_body(), usize::MAX).await.unwrap();
    let words = String::from_utf8(words.to_vec()).unwrap();
    for card in [
        "start", "glossary", "beyond", "practice", "open", "namespace", "prefix", "problems",
        "fix", "promote", "promoted", "export", "done", "paused", "ended",
    ] {
        assert!(words.contains(&format!("\n## {card}\n")), "tutorial card {card}");
    }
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
                    json!({"name":"Glossary","type":"glossary"}).to_string(),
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
                    json!({"name": long, "type": "glossary"}).to_string(),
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
                    json!({"name": "   ", "type": "glossary"}).to_string(),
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
                        "type": "glossary"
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
    for path in ["/docs", "/docs/api", "/docs/glossary", "/terms", "/terms/tire", "/terms/4f2a91c7",
        "/glossaries/87b63c8d", "/taxonomies/87b63c8d", "/taxonomies/87b63c8d/terms/4f2a91c7",
        "/thesauri/87b63c8d/about", "/skos/87b63c8d/import", "/ontologies/87b63c8d",
        "/taxonomies/87b63c8d/reports/terms", "/reports", "/reports/terms", "/docs/brand-kit", "/docs/brand-characters", "/docs/character-term", "/help", "/api"] {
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
                    json!({"name":"Workshop","type":"glossary"}).to_string(),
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

/// The setup is read only over HTTP, and the key never comes back out of the
/// machine at all. Changing which model gets called is the command line's job,
/// because this server has no authentication.
#[tokio::test]
async fn the_model_setup_cannot_be_changed_over_http() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("t.sqlite")).unwrap();
    db.seed_lookups().unwrap();

    // Set up the way the command line does: straight at the library.
    db.set_setting(conexus::extract::SETTING_MODEL, "grok-4.5").unwrap();
    db.set_setting(conexus::extract::SETTING_API_KEY, "xai-secret-value-4f2a")
        .unwrap();

    let app = router(AppState {
        db: Arc::new(Mutex::new(db)),
        project_name: "Test".into(),
    });

    let shown = app
        .clone()
        .oneshot(
            Request::get("/v1/tools/extract/config")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let shown = body_json(shown).await;
    assert_eq!(shown["configured"], true);
    assert_eq!(shown["model"], "grok-4.5");
    assert_eq!(shown["key_hint"], "ends 4f2a");
    assert_eq!(shown["key_from"], "this project's database");
    assert!(
        !shown.to_string().contains("xai-secret-value"),
        "the key must never be sent back"
    );

    // Nothing on this server will write it. A caller trying gets told the
    // method is not allowed, not a quiet success.
    for request in [
        Request::put("/v1/tools/extract/config")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"model":"something-else"}"#))
            .unwrap(),
        Request::delete("/v1/tools/extract/config")
            .body(Body::empty())
            .unwrap(),
    ] {
        let refused = app.clone().oneshot(request).await.unwrap();
        assert_eq!(
            refused.status(),
            StatusCode::METHOD_NOT_ALLOWED,
            "the setup must not be writable over HTTP"
        );
    }

    // The old ways of spending the key from a web page are gone too.
    for path in ["/v1/tools/extract/models", "/v1/tools/extract/check"] {
        let gone = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(gone.status(), StatusCode::NOT_FOUND, "{path} must be gone");
    }

    // The setup did not move.
    let after = app
        .clone()
        .oneshot(
            Request::get("/v1/tools/extract/config")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(body_json(after).await["model"], "grok-4.5");
}

/// Archive puts a list away and restore brings it back. Nothing is deleted:
/// the terms are still there, and the list is still in the answer with its
/// archived flag.
#[tokio::test]
async fn http_archives_and_restores_a_list() {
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
                .body(Body::from(json!({"name":"Car parts","type":"glossary"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let system = body_json(created).await;
    assert_eq!(system["archived"], false);
    let system_id = system["id"].as_str().unwrap().to_string();
    let added = app
        .clone()
        .oneshot(
            Request::post(format!("/v1/knowledge-based-systems/{system_id}/items"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"word":"Tire","definition":"The rubber ring on a wheel."}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(added.status(), StatusCode::CREATED);

    for (step, expected) in [("archive", true), ("restore", false)] {
        let res = app
            .clone()
            .oneshot(
                Request::post(format!("/v1/knowledge-based-systems/{system_id}/{step}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(body_json(res).await["archived"], expected);

        let listed = app
            .clone()
            .oneshot(Request::get("/v1/knowledge-based-systems").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let listed = body_json(listed).await;
        assert_eq!(listed[0]["archived"], expected, "the list is still in the answer");

        let items = app
            .clone()
            .oneshot(
                Request::get(format!("/v1/knowledge-based-systems/{system_id}/items"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(body_json(items).await.as_array().unwrap().len(), 1);
    }

    let missing = app
        .oneshot(
            Request::post("/v1/knowledge-based-systems/nope/archive")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

/// A model running on this machine wants no key, and asking for one used to
/// turn every local model away before it was ever tried.
#[test]
fn a_local_model_needs_no_key() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("t.sqlite")).unwrap();
    db.set_setting(conexus::extract::SETTING_PROVIDER, "local")
        .unwrap();
    db.set_setting(
        conexus::extract::SETTING_BASE_URL,
        "http://127.0.0.1:11434/v1",
    )
    .unwrap();
    db.set_setting(conexus::extract::SETTING_MODEL, "llama3.2")
        .unwrap();

    let config = conexus::extract::config_from(&db).unwrap();
    assert!(!config.has_key());
    assert!(
        config.is_ready(),
        "an address and a model is enough. A service that wants a key says 401."
    );
    assert!(config.is_local());
    assert_eq!(config.key_source, conexus::extract::KeySource::None);
}

/// A key written down for a service on the internet must not be posted to
/// whatever happens to be listening on this machine.
#[test]
fn a_stored_key_is_not_sent_to_a_local_address() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("t.sqlite")).unwrap();
    db.set_setting(conexus::extract::SETTING_MODEL, "llama3.2")
        .unwrap();
    db.set_setting(conexus::extract::SETTING_API_KEY, "xai-real-remote-key-4f2a")
        .unwrap();

    // Pointed at a service on the internet, the key goes.
    db.set_setting(conexus::extract::SETTING_BASE_URL, "https://api.x.ai/v1")
        .unwrap();
    let remote = conexus::extract::config_from(&db).unwrap();
    assert!(remote.sends_key());
    assert!(remote.withheld().is_none());

    // Pointed back at this machine, it stays where it is.
    db.set_setting(
        conexus::extract::SETTING_BASE_URL,
        "http://127.0.0.1:11434/v1",
    )
    .unwrap();
    let local = conexus::extract::config_from(&db).unwrap();
    assert!(local.has_key());
    assert!(!local.sends_key(), "a stored key must not go to localhost");
    assert!(local.withheld().unwrap().contains("not sent"));

    // Saying so in the shell, for that run, is a decision, so that one is sent.
    std::env::set_var(conexus::extract::KEY_ENV, "a-key-meant-for-the-local-server");
    let asked_for = conexus::extract::config_from(&db).unwrap();
    assert!(asked_for.sends_key());
    std::env::remove_var(conexus::extract::KEY_ENV);
}

/// A key named in a keychain item is never written into the database, and the
/// setup says out loud where the key came from.
#[test]
fn the_key_can_stay_out_of_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("t.sqlite")).unwrap();
    db.set_setting(conexus::extract::SETTING_MODEL, "grok-4.5")
        .unwrap();
    db.set_setting(conexus::extract::SETTING_API_KEY, "xai-stored-value-1111")
        .unwrap();

    // An environment key beats anything stored, and says so.
    std::env::set_var(conexus::extract::KEY_ENV, "xai-from-the-environment-2222");
    let config = conexus::extract::config_from(&db).unwrap();
    assert_eq!(config.key_source, conexus::extract::KeySource::Environment);
    assert_eq!(config.api_key, "xai-from-the-environment-2222");
    assert!(config.key_source.say().contains("CONEXUS_API_KEY"));
    std::env::remove_var(conexus::extract::KEY_ENV);

    let config = conexus::extract::config_from(&db).unwrap();
    assert_eq!(config.key_source, conexus::extract::KeySource::Stored);
    assert_eq!(config.api_key, "xai-stored-value-1111");
}

/// A key taken off the machine has to be gone from the file, not merely gone
/// from the table. SQLite leaves deleted bytes lying in the file, so a plain
/// delete leaves the key readable with `strings`.
#[test]
fn forgetting_a_key_takes_it_out_of_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.sqlite");
    let secret = "xai-a-very-secret-value-that-must-not-survive";
    {
        let db = Conexus::open_path(&path).unwrap();
        db.set_setting(conexus::extract::SETTING_API_KEY, secret)
            .unwrap();
    }
    let on_disk = std::fs::read(&path).unwrap();
    assert!(
        find(&on_disk, secret.as_bytes()),
        "the key should be in the file while it is set"
    );

    {
        let db = Conexus::open_path(&path).unwrap();
        db.forget_secret(conexus::extract::SETTING_API_KEY).unwrap();
        assert_eq!(
            db.setting(conexus::extract::SETTING_API_KEY).unwrap(),
            None
        );
    }
    let on_disk = std::fs::read(&path).unwrap();
    assert!(
        !find(&on_disk, secret.as_bytes()),
        "the key must not be readable in the file after forgetting it"
    );
}

fn find(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|slice| slice == needle)
}

/// A taxonomy is made from a glossary with a strategy sentence. It shows the
/// terms of the glossary with its own tree, and the list of ready-made
/// strategies can grow.
#[tokio::test]
async fn http_makes_a_taxonomy_over_a_glossary() {
    let dir = tempfile::tempdir().unwrap();
    let db = Conexus::open_path(dir.path().join("t.sqlite")).unwrap();
    db.seed_lookups().unwrap();
    let app = router(AppState {
        db: Arc::new(Mutex::new(db)),
        project_name: "Test".into(),
    });
    let send = |method: &str, path: String, body: Value| {
        let app = app.clone();
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        async move { app.oneshot(request).await.unwrap() }
    };
    let systems = "/v1/knowledge-based-systems".to_string();

    let glossary = body_json(
        send("POST", systems.clone(), json!({"name":"Car parts","type":"glossary"})).await,
    )
    .await;
    let glossary_id = glossary["id"].as_str().unwrap().to_string();
    let mut ids = Vec::new();
    for word in ["Car", "Engine"] {
        let term = body_json(
            send(
                "POST",
                format!("{systems}/{glossary_id}/items"),
                json!({"word": word, "definition": "A part."}),
            )
            .await,
        )
        .await;
        ids.push(term["id"].as_str().unwrap().to_string());
    }

    // A glossary has no tree.
    let refused = send(
        "PATCH",
        format!("{systems}/{glossary_id}/items/{}", ids[1]),
        json!({"parent_id": ids[0]}),
    )
    .await;
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);

    // A taxonomy needs a glossary and a strategy.
    let no_rule = send(
        "POST",
        systems.clone(),
        json!({"name":"By function","type":"taxonomy","glossary_id": glossary_id}),
    )
    .await;
    assert_eq!(no_rule.status(), StatusCode::BAD_REQUEST);

    let choices = body_json(
        send("GET", "/v1/taxonomy-hierarchy-strategies".into(), json!({})).await,
    )
    .await;
    assert_eq!(choices.as_array().unwrap().len(), 5);
    let sentence = choices[0]["sentence"].as_str().unwrap().to_string();
    let added = send(
        "POST",
        "/v1/taxonomy-hierarchy-strategies".into(),
        json!({"name":"By location","sentence":"Terms are grouped by the place of each thing."}),
    )
    .await;
    assert_eq!(added.status(), StatusCode::CREATED);

    let made = send(
        "POST",
        systems.clone(),
        json!({
            "name": "By function",
            "type": "taxonomy",
            "glossary_id": glossary_id,
            "taxonomy_hierarchy_strategy": sentence,
        }),
    )
    .await;
    assert_eq!(made.status(), StatusCode::CREATED);
    let taxonomy = body_json(made).await;
    assert_eq!(taxonomy["type"], "taxonomy");
    assert_eq!(taxonomy["glossary_id"], glossary_id.as_str());
    assert_eq!(taxonomy["taxonomy_hierarchy_strategy"], sentence.as_str());
    let taxonomy_id = taxonomy["id"].as_str().unwrap().to_string();

    let moved = send(
        "PATCH",
        format!("{systems}/{taxonomy_id}/items/{}", ids[1]),
        json!({"parent_id": ids[0]}),
    )
    .await;
    assert_eq!(moved.status(), StatusCode::OK);
    assert_eq!(body_json(moved).await["parent_id"], ids[0].as_str());

    // The tree is in the taxonomy. The glossary stays flat.
    let in_glossary = body_json(
        send("GET", format!("{systems}/{glossary_id}/items/{}", ids[1]), json!({})).await,
    )
    .await;
    assert!(in_glossary["parent_id"].is_null());
    let listed = body_json(
        send("GET", format!("{systems}/{taxonomy_id}/items"), json!({})).await,
    )
    .await;
    assert_eq!(listed.as_array().unwrap().len(), 2);

    let changed = body_json(
        send(
            "PATCH",
            format!("{systems}/{taxonomy_id}"),
            json!({"taxonomy_hierarchy_strategy": "Terms are grouped by size."}),
        )
        .await,
    )
    .await;
    assert_eq!(changed["taxonomy_hierarchy_strategy"], "Terms are grouped by size.");

    // A glossary that a taxonomy uses is not deleted.
    let kept = send("DELETE", format!("{systems}/{glossary_id}"), json!({})).await;
    assert_eq!(kept.status(), StatusCode::BAD_REQUEST);
}
