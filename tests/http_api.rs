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
