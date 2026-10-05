//! Scenarios: what a real caller does, start to finish.
//!
//! Each scenario is written once and run twice, once against the library in
//! process and once against the REST API. Nothing in here touches SQL or any
//! private function. See `docs/testing/testing.md`.

mod support;

use serde_json::json;
use support::{count, id_of, labels, text, words, Api, Fault};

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

#[tokio::test]
async fn product_structure_over_the_library() {
    product_structure(&Api::library("Terry MacGregor")).await;
}

#[tokio::test]
async fn product_structure_over_rest() {
    product_structure(&Api::rest("Terry MacGregor")).await;
}

#[tokio::test]
async fn concept_refusals_over_the_library() {
    concept_refusals(&Api::library("Terry MacGregor")).await;
}

#[tokio::test]
async fn concept_refusals_over_rest() {
    concept_refusals(&Api::rest("Terry MacGregor")).await;
}

#[tokio::test]
async fn concept_history_over_the_library() {
    concept_history(&Api::library("Terry MacGregor")).await;
}

#[tokio::test]
async fn concept_history_over_rest() {
    concept_history(&Api::rest("Terry MacGregor")).await;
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

/// A product team writes down the shape of its product: components, the
/// features inside them, and the parts of each feature. This is the concept
/// scheme loop, end to end.
async fn product_structure(api: &Api) {
    let who = api.name();

    let scheme = api
        .make_system(
            "Periscoped product",
            "The parts of the product, as a customer would name them.",
            "concept-scheme",
        )
        .await
        .unwrap();
    let scheme_id = id_of(&scheme);

    // Three levels, top first.
    let named = api
        .set_levels(&scheme_id, &["Component", "Feature", "Subfeature"])
        .await
        .unwrap();
    assert_eq!(
        named["levels"],
        json!(["Component", "Feature", "Subfeature"]),
        "{who}: the levels are stored in order"
    );

    // Blog > Listen > Playback speed control.
    let blog = api
        .add_concept(
            &scheme_id,
            json!({
                "pref_label": "Blog",
                "definition": "The articles we publish, and what a reader can do with them.",
                "lifecycle_status_id": conexus::LIFECYCLE_PUBLISHED_ID,
            }),
        )
        .await
        .unwrap();
    let blog_id = id_of(&blog);
    assert_eq!(blog["broader_id"], json!(null), "{who}: Blog is a top concept");

    let listen = api
        .add_concept(
            &scheme_id,
            json!({
                "pref_label": "Listen",
                "alt_labels": ["Audio", "Read aloud"],
                "definition": "I can listen to an article.",
                "broader_id": blog_id,
                "lifecycle_status_id": conexus::LIFECYCLE_PUBLISHED_ID,
            }),
        )
        .await
        .unwrap();
    let listen_id = id_of(&listen);
    assert_eq!(
        listen["alt_labels"],
        json!(["Audio", "Read aloud"]),
        "{who}: other names are kept, in order"
    );

    let speed = api
        .add_concept(
            &scheme_id,
            json!({ "pref_label": "Playback speed control", "broader_id": listen_id }),
        )
        .await
        .unwrap();
    let speed_id = id_of(&speed);
    assert_eq!(text(&speed, "definition"), "", "{who}: a definition may wait");

    // A second component, with nothing in it yet.
    let docs = api
        .add_concept(&scheme_id, json!({ "pref_label": "Docs" }))
        .await
        .unwrap();
    let docs_id = id_of(&docs);

    // Reading it back.
    assert_eq!(
        labels(&api.concepts(&scheme_id).await.unwrap()),
        vec!["Blog", "Docs", "Listen", "Playback speed control"],
        "{who}: every concept, by label"
    );
    assert_eq!(
        labels(&api.narrower(&scheme_id, &blog_id).await.unwrap()),
        vec!["Listen"],
        "{who}: what sits under Blog"
    );
    assert_eq!(
        labels(&api.concepts_by_label(&scheme_id, "Audio").await.unwrap()),
        vec!["Listen"],
        "{who}: an alternative label finds the concept"
    );

    let tree = api.tree(&scheme_id).await.unwrap();
    assert_eq!(count(&tree), 2, "{who}: two top concepts");
    assert_eq!(tree[0]["pref_label"], json!("Blog"));
    assert_eq!(tree[0]["level"], json!("Component"), "{who}: level from depth");
    let feature = &tree[0]["narrower"][0];
    assert_eq!(feature["pref_label"], json!("Listen"));
    assert_eq!(feature["level"], json!("Feature"));
    assert_eq!(feature["narrower"][0]["level"], json!("Subfeature"));
    assert_eq!(feature["narrower"][0]["depth"], json!(3));

    // Move the subfeature: first to the top, then back under Listen. Null
    // means "make it a top concept", which is not the same as leaving it out.
    let moved = api
        .change_concept(&scheme_id, &speed_id, json!({ "broader_id": null }))
        .await
        .unwrap();
    assert_eq!(moved["broader_id"], json!(null), "{who}: moved to the top");
    let renamed = api
        .change_concept(&scheme_id, &speed_id, json!({ "pref_label": "Playback speed" }))
        .await
        .unwrap();
    assert_eq!(renamed["broader_id"], json!(null), "{who}: left out stays put");
    api.change_concept(&scheme_id, &speed_id, json!({ "broader_id": listen_id }))
        .await
        .unwrap();
    assert_eq!(
        labels(&api.narrower(&scheme_id, &listen_id).await.unwrap()),
        vec!["Playback speed"],
        "{who}: moved back under Listen"
    );

    // Delete a leaf.
    api.drop_concept(&scheme_id, &docs_id).await.unwrap();
    assert_eq!(
        api.concept(&scheme_id, &docs_id).await,
        Err(Fault::NotFound),
        "{who}: Docs is gone"
    );

    // SKOS out the other side.
    let turtle = api.turtle(&scheme_id, None, false).await.unwrap();
    assert!(turtle.contains("a skos:ConceptScheme"), "{who}: the scheme");
    assert!(turtle.contains("skos:prefLabel \"Listen\"@en"), "{who}: a label");
    assert!(turtle.contains("skos:altLabel \"Audio\"@en"), "{who}: another name");
    assert!(
        turtle.contains(&format!("skos:broader <urn:conexus:{scheme_id}:{blog_id}>")),
        "{who}: Listen sits under Blog"
    );
    assert!(turtle.contains("skos:topConceptOf"), "{who}: Blog is at the top");
    assert!(
        turtle.contains("a skos:Collection") && turtle.contains("\"Subfeature\"@en"),
        "{who}: each level is a collection"
    );

    let base = "https://periscoped.io/product/";
    let published = api.turtle(&scheme_id, Some(base), true).await.unwrap();
    assert!(
        published.contains(&format!("<{base}{listen_id}>")),
        "{who}: a base gives web addresses"
    );
    assert!(
        !published.contains("Playback speed"),
        "{who}: a draft is left out of a published export"
    );

    // The report draws the outline and names the gap.
    let report = api.concepts_report(&scheme_id).await.unwrap();
    assert!(report.contains("Concept tree"), "{who}: report title");
    assert!(report.contains("Playback speed"), "{who}: report lists concepts");
    assert!(
        report.contains("1 of 3 concepts have no definition yet"),
        "{who}: report flags the missing definition"
    );
    let overview = api.overview_report().await.unwrap();
    assert!(overview.contains("concept-scheme"), "{who}: overview names the type");
}

/// What a concept scheme will not accept. Each refusal is checked by name, and
/// none of them may leave anything half written.
async fn concept_refusals(api: &Api) {
    let who = api.name();

    let scheme = api
        .make_system("Product", "", "concept-scheme")
        .await
        .unwrap();
    let scheme_id = id_of(&scheme);
    api.set_levels(&scheme_id, &["Component", "Feature", "Subfeature"])
        .await
        .unwrap();
    let blog = id_of(
        &api.add_concept(&scheme_id, json!({ "pref_label": "Blog" }))
            .await
            .unwrap(),
    );
    let listen = id_of(
        &api.add_concept(&scheme_id, json!({ "pref_label": "Listen", "broader_id": blog }))
            .await
            .unwrap(),
    );
    let speed = id_of(
        &api.add_concept(&scheme_id, json!({ "pref_label": "Speed", "broader_id": listen }))
            .await
            .unwrap(),
    );

    // One preferred label per idea in a scheme.
    assert_eq!(
        api.add_concept(&scheme_id, json!({ "pref_label": "Blog" })).await,
        Err(Fault::Conflict),
        "{who}: the same preferred label twice is a conflict"
    );
    assert_eq!(
        api.change_concept(&scheme_id, &listen, json!({ "pref_label": "Blog" }))
            .await,
        Err(Fault::Conflict),
        "{who}: renaming onto a label in use is a conflict"
    );

    // An alternative label is another name, not the same one again.
    assert_eq!(
        api.add_concept(
            &scheme_id,
            json!({ "pref_label": "Search", "alt_labels": ["Search"] })
        )
        .await,
        Err(Fault::Conflict),
        "{who}: an alternative label equal to the preferred label is a conflict"
    );

    // No levels below the last one.
    assert_eq!(
        api.add_concept(&scheme_id, json!({ "pref_label": "Too deep", "broader_id": speed }))
            .await,
        Err(Fault::Conflict),
        "{who}: a fourth level is a conflict"
    );
    let docs = id_of(
        &api.add_concept(&scheme_id, json!({ "pref_label": "Docs" }))
            .await
            .unwrap(),
    );
    assert_eq!(
        api.change_concept(&scheme_id, &listen, json!({ "broader_id": speed }))
            .await,
        Err(Fault::Conflict),
        "{who}: a concept cannot sit under its own child"
    );
    assert_eq!(
        api.change_concept(&scheme_id, &blog, json!({ "broader_id": blog }))
            .await,
        Err(Fault::Conflict),
        "{who}: a concept cannot sit under itself"
    );
    assert_eq!(
        api.change_concept(&scheme_id, &listen, json!({ "broader_id": docs }))
            .await
            .map(|c| c["broader_id"].clone()),
        Ok(json!(docs)),
        "{who}: a feature may move to another component"
    );
    assert_eq!(
        api.change_concept(&scheme_id, &blog, json!({ "broader_id": speed }))
            .await,
        Err(Fault::Conflict),
        "{who}: moving a component under a subfeature is too deep"
    );
    assert_eq!(
        api.set_levels(&scheme_id, &["Component", "Feature"]).await,
        Err(Fault::Conflict),
        "{who}: fewer levels than the tree is deep is a conflict"
    );

    // A branch cannot be deleted from under its leaves.
    assert_eq!(
        api.drop_concept(&scheme_id, &docs).await,
        Err(Fault::Conflict),
        "{who}: deleting a concept with concepts under it is a conflict"
    );

    // Blank, too long, too many.
    assert_eq!(
        api.add_concept(&scheme_id, json!({ "pref_label": "  " })).await,
        Err(Fault::Refused),
        "{who}: a blank label is refused"
    );
    assert_eq!(
        api.add_concept(&scheme_id, json!({ "pref_label": "x".repeat(121) }))
            .await,
        Err(Fault::Refused),
        "{who}: an oversize label is refused"
    );
    let many: Vec<String> = (0..21).map(|n| format!("Name {n}")).collect();
    assert_eq!(
        api.add_concept(&scheme_id, json!({ "pref_label": "Many", "alt_labels": many }))
            .await,
        Err(Fault::Refused),
        "{who}: too many alternative labels is refused"
    );
    assert_eq!(
        api.set_levels(&scheme_id, &["1", "2", "3", "4", "5", "6", "7"]).await,
        Err(Fault::Refused),
        "{who}: too many levels is refused"
    );
    assert_eq!(
        api.turtle(&scheme_id, Some("not an address"), false).await,
        Err(Fault::Refused),
        "{who}: a base with a space is refused"
    );

    // Wrong type, and things that are not there.
    let glossary = api.make_system("Glossary", "", "terms-list").await.unwrap();
    assert_eq!(
        api.add_concept(&id_of(&glossary), json!({ "pref_label": "Car" }))
            .await,
        Err(Fault::Conflict),
        "{who}: concepts on a terms list is a conflict"
    );
    assert_eq!(
        api.add_term(&scheme_id, "Car", "Nope.").await,
        Err(Fault::Conflict),
        "{who}: terms on a concept scheme is a conflict"
    );
    assert_eq!(
        api.add_concept(&scheme_id, json!({ "pref_label": "Orphan", "broader_id": "no-such-concept" }))
            .await,
        Err(Fault::NotFound),
        "{who}: a parent that is not there is not found"
    );

    // Nothing above left a trace.
    assert_eq!(
        count(&api.concepts(&scheme_id).await.unwrap()),
        4,
        "{who}: only the four good concepts exist"
    );
}

/// Every change to a concept is written down, and any of it can be put back,
/// even a concept that was deleted.
async fn concept_history(api: &Api) {
    let who = api.name();

    let scheme = api
        .make_system("Product", "", "concept-scheme")
        .await
        .unwrap();
    let scheme_id = id_of(&scheme);
    let blog = id_of(
        &api.add_concept(&scheme_id, json!({ "pref_label": "Blog" }))
            .await
            .unwrap(),
    );
    let listen = id_of(
        &api.add_concept(
            &scheme_id,
            json!({ "pref_label": "Listen", "definition": "Original.", "broader_id": blog }),
        )
        .await
        .unwrap(),
    );
    api.change_concept(
        &scheme_id,
        &listen,
        json!({ "definition": "Changed.", "alt_labels": ["Audio"] }),
    )
    .await
    .unwrap();

    let versions = api.versions(&listen).await.unwrap();
    assert_eq!(count(&versions), 2, "{who}: one version per change");
    assert_eq!(
        text(&versions[1], "user_id"),
        "Terry MacGregor",
        "{who}: who made the change is kept"
    );
    assert_eq!(text(&versions[1], "object_type"), "concept");

    api.restore(&listen, 1).await.unwrap();
    let back = api.concept(&scheme_id, &listen).await.unwrap();
    assert_eq!(text(&back, "definition"), "Original.", "{who}: restored");
    assert_eq!(back["alt_labels"], json!([]), "{who}: alternative labels too");

    // Delete it, then bring it back.
    api.drop_concept(&scheme_id, &listen).await.unwrap();
    api.restore(&listen, 3).await.unwrap();
    let returned = api.concept(&scheme_id, &listen).await.unwrap();
    assert_eq!(text(&returned, "broader_id"), blog, "{who}: back under Blog");

    // Levels are part of the scheme, so they have history too.
    api.set_levels(&scheme_id, &["Component", "Feature"]).await.unwrap();
    api.set_levels(&scheme_id, &[]).await.unwrap();
    let scheme_versions = api.versions(&scheme_id).await.unwrap();
    assert_eq!(count(&scheme_versions), 3, "{who}: made, levels set, levels cleared");
    api.restore(&scheme_id, 2).await.unwrap();
    assert_eq!(
        api.system(&scheme_id).await.unwrap()["levels"],
        json!(["Component", "Feature"]),
        "{who}: levels restored"
    );

    // Deleting the scheme takes its concepts with it.
    api.drop_system(&scheme_id).await.unwrap();
    assert_eq!(
        api.concept(&scheme_id, &blog).await,
        Err(Fault::NotFound),
        "{who}: the concepts went with the scheme"
    );
}
