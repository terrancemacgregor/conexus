//! Scenarios: what a real caller does, start to finish.
//!
//! Each scenario is written once and run twice, once against the library in
//! process and once against the REST API. Nothing in here touches SQL or any
//! private function. See `docs/testing/testing.md`.

mod support;

use serde_json::json;
use support::{count, id_of, text, words, Api, Fault};

#[tokio::test]
async fn workshop_over_the_library() {
    workshop(&Api::library("Terry MacGregor")).await;
}

#[tokio::test]
async fn workshop_over_rest() {
    workshop(&Api::rest("Terry MacGregor")).await;
}

#[tokio::test]
async fn refusals_over_the_library() {
    refusals(&Api::library("Terry MacGregor")).await;
}

#[tokio::test]
async fn refusals_over_rest() {
    refusals(&Api::rest("Terry MacGregor")).await;
}

#[tokio::test]
async fn history_over_the_library() {
    history(&Api::library("Terry MacGregor")).await;
}

#[tokio::test]
async fn history_over_rest() {
    history(&Api::rest("Terry MacGregor")).await;
}

/// A car workshop writes down the words it uses, changes its mind twice, and
/// reads the result back. This is the everyday loop, end to end.
async fn workshop(api: &Api) {
    let who = api.name();

    // Nothing to start with.
    let systems = api.systems().await.unwrap();
    assert_eq!(count(&systems), 0, "{who}: a new store holds nothing");

    // One glossary, with a line saying what it is for.
    let glossary = api
        .make_system(
            "Workshop glossary",
            "The words the parts desk uses with customers.",
            "terms-list",
        )
        .await
        .unwrap();
    let glossary_id = id_of(&glossary);
    assert_eq!(text(&glossary, "knowledge_based_system_name"), "Workshop glossary");
    assert_eq!(
        text(&glossary, "description"),
        "The words the parts desk uses with customers.",
        "{who}: the short description comes back as it went in"
    );
    assert_eq!(
        text(&glossary, "long_description"),
        "",
        "{who}: a new system has no detailed description yet"
    );

    // Three words.
    for (word, meaning) in [
        ("Car", "A road vehicle with four wheels that carries people."),
        ("Engine", "The machine that makes a car move."),
        ("Tire", "The rubber covering on a wheel that meets the road."),
    ] {
        api.add_term(&glossary_id, word, meaning).await.unwrap();
    }
    let listed = api.terms(&glossary_id).await.unwrap();
    assert_eq!(count(&listed), 3, "{who}: three words went in");

    // Look one up the way another program would.
    let car = api.term_by_word(&glossary_id, "Car").await.unwrap();
    assert_eq!(
        text(&car, "definition"),
        "A road vehicle with four wheels that carries people.",
        "{who}: lookup by word finds the meaning"
    );

    // The desk decides Tire needs shorter words.
    let tire_id = id_of(&api.term_by_word(&glossary_id, "Tire").await.unwrap());
    let changed = api
        .change_term(
            &glossary_id,
            &tire_id,
            json!({ "definition": "The rubber cover on a wheel." }),
        )
        .await
        .unwrap();
    assert_eq!(text(&changed, "definition"), "The rubber cover on a wheel.");
    assert_eq!(
        text(&changed, "word"),
        "Tire",
        "{who}: a change to one field leaves the others alone"
    );

    // The whole story about the glossary goes on the system, not on a word.
    let told = api
        .change_system(
            &glossary_id,
            json!({ "long_description": "Agreed by the parts desk and the service manager." }),
        )
        .await
        .unwrap();
    assert_eq!(
        text(&told, "long_description"),
        "Agreed by the parts desk and the service manager."
    );
    assert_eq!(
        text(&told, "description"),
        "The words the parts desk uses with customers.",
        "{who}: the short description survives a change to the detailed one"
    );

    // Engine turns out to belong to the workshop manual, not the glossary.
    let engine_id = id_of(&api.term_by_word(&glossary_id, "Engine").await.unwrap());
    api.drop_term(&glossary_id, &engine_id).await.unwrap();
    let left = api.terms(&glossary_id).await.unwrap();
    assert_eq!(words(&left), vec!["Car", "Tire"], "{who}: Engine is gone");
    assert_eq!(
        api.term_by_word(&glossary_id, "Engine").await,
        Err(Fault::NotFound),
        "{who}: looking up a deleted word finds nothing"
    );

    // The report says the same thing the API does.
    let report = api.system_report(&glossary_id).await.unwrap();
    assert!(report.contains("Car"), "{who}: the report holds Car");
    assert!(report.contains("Tire"), "{who}: the report holds Tire");
    assert!(!report.contains("Engine"), "{who}: the report drops Engine");
    assert!(
        report.contains("The words the parts desk uses with customers."),
        "{who}: the report opens with what the list is for"
    );

    let overview = api.overview_report().await.unwrap();
    assert!(overview.contains("Workshop glossary"), "{who}: the overview lists the glossary");

    // Put the whole thing away.
    api.drop_system(&glossary_id).await.unwrap();
    assert_eq!(
        api.system(&glossary_id).await,
        Err(Fault::NotFound),
        "{who}: a deleted system is gone"
    );
    assert_eq!(count(&api.systems().await.unwrap()), 0, "{who}: and nothing is left");
}

/// What Conexus will not accept, and the answer it gives. A caller has to be
/// able to tell these apart, so each one is checked by name.
async fn refusals(api: &Api) {
    let who = api.name();

    let glossary = api.make_system("Glossary", "", "terms-list").await.unwrap();
    let glossary_id = id_of(&glossary);

    // A word can only be in a list once.
    api.add_term(&glossary_id, "Car", "First.").await.unwrap();
    assert_eq!(
        api.add_term(&glossary_id, "Car", "Second.").await,
        Err(Fault::Conflict),
        "{who}: the same word twice is a conflict"
    );

    // A type that does not hold items says so, rather than half working.
    let taxonomy = api.make_system("Parts tree", "", "taxonomy").await.unwrap();
    assert_eq!(
        api.add_term(&id_of(&taxonomy), "Car", "Nope.").await,
        Err(Fault::Conflict),
        "{who}: items on a system that holds none is a conflict"
    );

    // Blank where words are needed.
    assert_eq!(
        api.make_system("   ", "", "terms-list").await,
        Err(Fault::Refused),
        "{who}: a blank name is refused"
    );
    assert_eq!(
        api.add_term(&glossary_id, "Brake", "  ").await,
        Err(Fault::Refused),
        "{who}: a blank definition is refused"
    );

    // More text than the field will hold.
    let far_too_long = "x".repeat(5_000);
    assert_eq!(
        api.make_system(&far_too_long, "", "terms-list").await,
        Err(Fault::Refused),
        "{who}: an oversize name is refused"
    );
    assert_eq!(
        api.change_system(&glossary_id, json!({ "description": far_too_long.clone() }))
            .await,
        Err(Fault::Refused),
        "{who}: an oversize short description is refused"
    );
    assert_eq!(
        api.add_term(&glossary_id, &far_too_long, "Fine.").await,
        Err(Fault::Refused),
        "{who}: an oversize word is refused"
    );

    // Things that are not there.
    assert_eq!(
        api.system("00000000-0000-4000-8000-999999999999").await,
        Err(Fault::NotFound),
        "{who}: an unknown system is not found"
    );
    assert_eq!(
        api.change_term(&glossary_id, "no-such-term", json!({ "word": "X" }))
            .await,
        Err(Fault::NotFound),
        "{who}: an unknown term is not found"
    );
    assert_eq!(
        api.restore(&glossary_id, 999).await,
        Err(Fault::NotFound),
        "{who}: an unknown version is not found"
    );

    // A refusal must change nothing.
    assert_eq!(
        text(&api.system(&glossary_id).await.unwrap(), "knowledge_based_system_name"),
        "Glossary",
        "{who}: the system is as it was before the refusals"
    );
    assert_eq!(
        count(&api.terms(&glossary_id).await.unwrap()),
        1,
        "{who}: no half written term was left behind"
    );
}

/// Every change is written down, with who made it, and any of it can be put
/// back. This is the part a team has to be able to trust.
async fn history(api: &Api) {
    let who = api.name();

    let glossary = api.make_system("Glossary", "First line.", "terms-list").await.unwrap();
    let glossary_id = id_of(&glossary);
    let tire = api
        .add_term(&glossary_id, "Tire", "Original meaning.")
        .await
        .unwrap();
    let tire_id = id_of(&tire);

    // Making a thing is version one.
    let versions = api.versions(&tire_id).await.unwrap();
    assert_eq!(count(&versions), 1, "{who}: making a term writes version one");
    assert_eq!(
        text(&versions[0], "user_id"),
        "Terry MacGregor",
        "{who}: the version says who made it"
    );

    // Two changes, two more versions.
    api.change_term(&glossary_id, &tire_id, json!({ "definition": "Second meaning." }))
        .await
        .unwrap();
    api.change_term(&glossary_id, &tire_id, json!({ "definition": "Third meaning." }))
        .await
        .unwrap();
    let versions = api.versions(&tire_id).await.unwrap();
    assert_eq!(count(&versions), 3, "{who}: each change writes a version");
    assert_eq!(
        versions[0]["version_number"], 1,
        "{who}: versions come back oldest first"
    );
    assert!(
        text(&versions[0], "state_json").contains("Original meaning."),
        "{who}: version one still holds what it held"
    );
    let stamp = text(&versions[0], "changed_at");
    assert!(
        stamp.ends_with("+00:00") || stamp.ends_with('Z'),
        "{who}: times are stored in UTC, got {stamp}"
    );

    // Put it back to the first meaning.
    api.restore(&tire_id, 1).await.unwrap();
    let back = api.term_by_word(&glossary_id, "Tire").await.unwrap();
    assert_eq!(
        text(&back, "definition"),
        "Original meaning.",
        "{who}: restore puts the old meaning back"
    );

    // Restoring is itself a change, so the history grows rather than losing a step.
    let versions = api.versions(&tire_id).await.unwrap();
    assert_eq!(
        count(&versions),
        4,
        "{who}: restoring writes a version instead of rewriting one"
    );
    assert!(
        text(&versions[2], "state_json").contains("Third meaning."),
        "{who}: the meaning we moved away from is still readable"
    );

    // A knowledge system keeps its own history, the same way.
    api.change_system(&glossary_id, json!({ "description": "Second line." }))
        .await
        .unwrap();
    let system_versions = api.versions(&glossary_id).await.unwrap();
    assert!(
        count(&system_versions) >= 2,
        "{who}: a system records its own changes"
    );
    api.restore(&glossary_id, 1).await.unwrap();
    assert_eq!(
        text(&api.system(&glossary_id).await.unwrap(), "description"),
        "First line.",
        "{who}: a system can be put back too"
    );
}
