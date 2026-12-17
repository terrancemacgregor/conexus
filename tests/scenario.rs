//! Scenarios: what a real caller does, start to finish.
//!
//! Each scenario is written once and run twice, once against the library in
//! process and once against the REST API. Nothing in here touches SQL or any
//! private function. See `docs/testing/testing.md`.

mod support;

use serde_json::{json, Value};
use support::{count, id_of, text, words, Api, Fault};

/// Run one scenario twice: once on the library, once on REST.
macro_rules! on_both_drivers {
    ($scenario:ident, $library:ident, $rest:ident) => {
        #[tokio::test]
        async fn $library() {
            $scenario(&Api::library("Terry MacGregor")).await;
        }

        #[tokio::test]
        async fn $rest() {
            $scenario(&Api::rest("Terry MacGregor")).await;
        }
    };
}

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
            "glossary",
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

    let glossary = api.make_system("Glossary", "", "glossary").await.unwrap();
    let glossary_id = id_of(&glossary);

    // A word can only be in a list once.
    api.add_term(&glossary_id, "Car", "First.").await.unwrap();
    assert_eq!(
        api.add_term(&glossary_id, "Car", "Second.").await,
        Err(Fault::Conflict),
        "{who}: the same word twice is a conflict"
    );

    // A type that does not hold items says so, rather than half working.
    let other_type = api.make_system("Parts model", "", "ontology").await.unwrap();
    assert_eq!(
        api.add_term(&id_of(&other_type), "Car", "Nope.").await,
        Err(Fault::Conflict),
        "{who}: items on a system that holds none is a conflict"
    );

    // Blank where words are needed.
    assert_eq!(
        api.make_system("   ", "", "glossary").await,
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
        api.make_system(&far_too_long, "", "glossary").await,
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

    let glossary = api.make_system("Glossary", "First line.", "glossary").await.unwrap();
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

/* ---------- promotion: a glossary becomes a SKOS list ----------

   The eight things the promotion plan says must hold, one scenario each, and
   then the rules around them. Every scenario runs on both drivers. */

on_both_drivers!(
    a_dry_run_changes_nothing,
    a_dry_run_changes_nothing_over_the_library,
    a_dry_run_changes_nothing_over_rest
);
on_both_drivers!(
    one_concept_id_for_two_terms_blocks_promotion,
    one_concept_id_for_two_terms_blocks_promotion_over_the_library,
    one_concept_id_for_two_terms_blocks_promotion_over_rest
);
on_both_drivers!(
    promotion_keeps_every_id,
    promotion_keeps_every_id_over_the_library,
    promotion_keeps_every_id_over_rest
);
on_both_drivers!(
    promotion_writes_a_version,
    promotion_writes_a_version_over_the_library,
    promotion_writes_a_version_over_rest
);
on_both_drivers!(
    a_second_promotion_is_refused,
    a_second_promotion_is_refused_over_the_library,
    a_second_promotion_is_refused_over_rest
);
on_both_drivers!(
    a_new_term_gets_the_suggested_concept_id,
    a_new_term_gets_the_suggested_concept_id_over_the_library,
    a_new_term_gets_the_suggested_concept_id_over_rest
);
on_both_drivers!(
    a_deleted_concept_id_is_never_used_again,
    a_deleted_concept_id_is_never_used_again_over_the_library,
    a_deleted_concept_id_is_never_used_again_over_rest
);
on_both_drivers!(
    the_turtle_export_parses,
    the_turtle_export_parses_over_the_library,
    the_turtle_export_parses_over_rest
);
on_both_drivers!(
    promotion_problems,
    promotion_problems_over_the_library,
    promotion_problems_over_rest
);
on_both_drivers!(
    vocabulary_rules,
    vocabulary_rules_over_the_library,
    vocabulary_rules_over_rest
);

const NAMESPACE: &str = "https://periscoped.io/vocab/quickbooks/";
const PREFIX: &str = "quickbooks";

/* ---------- search over every list ---------- */

on_both_drivers!(
    search_looks_in_every_list,
    search_looks_in_every_list_over_the_library,
    search_looks_in_every_list_over_rest
);

/// One search finds a text in every list, with the best hits first, and
/// says which list holds each term.
async fn search_looks_in_every_list(api: &Api) {
    let who = api.name();
    let cars = id_of(&api.make_system("Car parts", "", "glossary").await.unwrap());
    api.add_term(&cars, "Tire", "The rubber cover on a wheel.").await.unwrap();
    api.add_term(&cars, "Tire pressure", "How hard the air pushes inside a tire.")
        .await
        .unwrap();
    api.add_term(&cars, "Spare wheel", "A fifth wheel with its own TIRE, kept in the trunk.")
        .await
        .unwrap();
    let shop = id_of(&api.make_system("Shop words", "", "glossary").await.unwrap());
    api.add_term(&shop, "Retire", "Take a product off sale.").await.unwrap();
    api.add_term(&shop, "Invoice", "A bill that a business sends to a customer.")
        .await
        .unwrap();

    let hits = api.search("tire").await.unwrap();
    let found: Vec<(String, String, String)> = hits
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| {
            (
                text(&hit["term"], "word"),
                text(hit, "knowledge_based_system_name"),
                text(hit, "matched_in"),
            )
        })
        .collect();
    let row = |word: &str, list: &str, place: &str| (word.to_string(), list.to_string(), place.to_string());
    assert_eq!(
        found,
        vec![
            row("Tire", "Car parts", "word"),
            row("Tire pressure", "Car parts", "word"),
            row("Retire", "Shop words", "word"),
            row("Spare wheel", "Car parts", "definition"),
        ],
        "{who}: the same word first, then a word that starts with it, then a word that has it, then a definition"
    );

    // An other name is found too. Only a SKOS list has other names.
    let books = quickbooks_list(api).await;
    api.promote(&books, promotion(false)).await.unwrap();
    let bank = api.term_by_word(&books, "Bank transaction").await.unwrap();
    let bank = bank.as_array().map(|rows| rows[0].clone()).unwrap_or(bank);
    api.change_term(&books, &id_of(&bank), json!({ "alt_labels": ["Bank feed line"] }))
        .await
        .unwrap();
    let hits = api.search("FEED").await.unwrap();
    assert_eq!(count(&hits), 1, "{who}: case does not matter");
    assert_eq!(text(&hits[0], "matched_in"), "alt_label", "{who}: found in an other name");
    assert_eq!(text(&hits[0], "type"), "skos", "{who}: the hit says the type of its list");

    // A taxonomy shows the terms of its glossary. The search finds each term
    // one time, in the glossary.
    api.make_taxonomy("Car parts by assembly", &cars).await.unwrap();
    let hits = api.search("tire").await.unwrap();
    assert_eq!(count(&hits), 4, "{who}: a taxonomy adds no second hit");
    assert!(
        hits.as_array().unwrap().iter().all(|hit| text(hit, "type") == "glossary"),
        "{who}: each hit is in the glossary that holds the term"
    );

    // An archived list is not searched, and comes back when it is restored.
    api.archive(&shop, true).await.unwrap();
    let hits = api.search("tire").await.unwrap();
    assert_eq!(count(&hits), 3, "{who}: the archived list is not searched");
    api.archive(&shop, false).await.unwrap();
    assert_eq!(count(&api.search("tire").await.unwrap()), 4, "{who}: a restored list is searched again");

    assert_eq!(count(&api.search("zebra").await.unwrap()), 0, "{who}: no hit is an empty list");
    assert!(
        matches!(api.search("  ").await, Err(Fault::Refused)),
        "{who}: a blank search is refused"
    );
}

/// The things QuickBooks keeps track of, as a glossary with three terms.
/// Returns the id of the list.
async fn quickbooks_list(api: &Api) -> String {
    let list = api
        .make_system(
            "QuickBooks objects",
            "The things QuickBooks keeps track of.",
            "glossary",
        )
        .await
        .unwrap();
    let list_id = id_of(&list);
    for (word, meaning) in [
        ("Account", "A place where QuickBooks keeps a running total of money."),
        (
            "Bank transaction",
            "One line that QuickBooks downloads from a connected bank or card account.",
        ),
        ("Invoice", "A bill that a business sends to a customer."),
    ] {
        api.add_term(&list_id, word, meaning).await.unwrap();
    }
    list_id
}

/// The body of a promotion to a SKOS list.
fn promotion(dry_run: bool) -> Value {
    json!({
        "to": "skos",
        "namespace": NAMESPACE,
        "prefix": PREFIX,
        "dry_run": dry_run,
    })
}

/// The kinds of problem a preview names, in the order it gave them.
fn problem_kinds(preview: &Value) -> Vec<String> {
    preview["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| text(problem, "kind"))
        .collect()
}

/// Everything a caller can read about a list: the list, its terms, and the
/// whole history of the list and of every term. If a call changed anything at
/// all, this reads back different.
async fn everything_about(api: &Api, list_id: &str) -> Value {
    let terms = api.terms(list_id).await.unwrap();
    let mut histories = vec![api.versions(list_id).await.unwrap()];
    for term in terms.as_array().unwrap() {
        histories.push(api.versions(&id_of(term)).await.unwrap());
    }
    json!({
        "list": api.system(list_id).await.unwrap(),
        "terms": terms,
        "histories": histories,
    })
}

/// Test 1. A dry run says what a promotion would do, and changes nothing.
async fn a_dry_run_changes_nothing(api: &Api) {
    let who = api.name();
    let list_id = quickbooks_list(api).await;
    let before = everything_about(api, &list_id).await;

    let preview = api.promote(&list_id, promotion(true)).await.unwrap();

    assert_eq!(preview["can_promote"], true, "{who}: nothing blocks this list");
    assert_eq!(count(&preview["problems"]), 0, "{who}: so the preview names no problem");
    let concepts = preview["concepts"].as_array().unwrap();
    assert_eq!(concepts.len(), 3, "{who}: the preview names every term");
    let bank = concepts
        .iter()
        .find(|concept| text(concept, "word") == "Bank transaction")
        .unwrap();
    assert_eq!(
        text(bank, "concept_id"),
        "bank_transaction",
        "{who}: the concept id comes from the word"
    );
    assert_eq!(
        text(bank, "notation"),
        "quickbooks.bank_transaction",
        "{who}: the notation is the prefix, a dot, and the concept id"
    );
    assert_eq!(
        text(bank, "uri"),
        "https://periscoped.io/vocab/quickbooks/bank_transaction",
        "{who}: the address is the namespace plus the concept id"
    );

    // A dry run with problems changes nothing either.
    let blocked = api
        .promote(
            &list_id,
            json!({ "to": "skos", "namespace": "nowhere", "prefix": "", "dry_run": true }),
        )
        .await
        .unwrap();
    assert_eq!(blocked["can_promote"], false, "{who}: a bad namespace blocks");

    assert_eq!(
        everything_about(api, &list_id).await,
        before,
        "{who}: the list, its terms and all their history are as they were"
    );
    assert_eq!(
        text(&api.system(&list_id).await.unwrap(), "type"),
        "glossary",
        "{who}: and it is still a glossary"
    );
}

/// Test 2. Two terms that make the same concept id block promotion, and the
/// preview names both of them.
async fn one_concept_id_for_two_terms_blocks_promotion(api: &Api) {
    let who = api.name();
    let list_id = quickbooks_list(api).await;
    // "Bank-transaction" makes bank_transaction too.
    let twin = api
        .add_term(&list_id, "Bank-transaction", "The same thing, written another way.")
        .await
        .unwrap();
    let bank_id = id_of(&api.term_by_word(&list_id, "Bank transaction").await.unwrap());
    let twin_id = id_of(&twin);

    let preview = api.promote(&list_id, promotion(true)).await.unwrap();
    assert_eq!(preview["can_promote"], false, "{who}: the clash blocks promotion");
    let clash = preview["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|problem| text(problem, "kind") == "same_concept_id")
        .unwrap_or_else(|| panic!("{who}: the preview names the clash"));
    let named: Vec<&str> = clash["item_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap())
        .collect();
    assert!(
        named.contains(&bank_id.as_str()) && named.contains(&twin_id.as_str()),
        "{who}: both terms are named, got {named:?}"
    );
    let message = text(clash, "message");
    assert!(
        message.contains("Bank transaction") && message.contains("Bank-transaction"),
        "{who}: and both words are in the sentence a person reads: {message}"
    );

    // The real promotion is refused while the problem remains.
    assert_eq!(
        api.promote(&list_id, promotion(false)).await,
        Err(Fault::Conflict),
        "{who}: promotion is refused while a problem remains"
    );
    assert_eq!(
        text(&api.system(&list_id).await.unwrap(), "type"),
        "glossary",
        "{who}: and the refusal changed nothing"
    );

    // The person gives one of the two its own concept id, and it goes through.
    let mut fixed = promotion(false);
    fixed["concept_ids"] = json!({ twin_id.clone(): "bank_transaction_old" });
    api.promote(&list_id, fixed).await.unwrap();
    let twin = api.term_by_word(&list_id, "Bank-transaction").await.unwrap();
    assert_eq!(
        text(&twin, "concept_id"),
        "bank_transaction_old",
        "{who}: a concept id the person chose is the one that is stored"
    );
}

/// Test 3. After promotion the list id and every item id are the same.
async fn promotion_keeps_every_id(api: &Api) {
    let who = api.name();
    let list_id = quickbooks_list(api).await;
    let before = api.terms(&list_id).await.unwrap();
    let ids_before: Vec<(String, String)> = before
        .as_array()
        .unwrap()
        .iter()
        .map(|term| (text(term, "word"), id_of(term)))
        .collect();
    // One term is published before promotion, the rest are drafts.
    let invoice_id = id_of(&api.term_by_word(&list_id, "Invoice").await.unwrap());
    api.change_term(
        &list_id,
        &invoice_id,
        json!({ "lifecycle_status_id": conexus::LIFECYCLE_PUBLISHED_ID }),
    )
    .await
    .unwrap();

    let promoted = api.promote(&list_id, promotion(false)).await.unwrap();

    assert_eq!(id_of(&promoted), list_id, "{who}: the list keeps its id");
    assert_eq!(text(&promoted, "type"), "skos");
    assert_eq!(text(&promoted, "namespace"), NAMESPACE);
    assert_eq!(text(&promoted, "prefix"), PREFIX);
    assert_eq!(
        text(&promoted, "knowledge_based_system_name"),
        "QuickBooks objects",
        "{who}: the name is as it was"
    );

    let after = api.terms(&list_id).await.unwrap();
    let ids_after: Vec<(String, String)> = after
        .as_array()
        .unwrap()
        .iter()
        .map(|term| (text(term, "word"), id_of(term)))
        .collect();
    assert_eq!(ids_after, ids_before, "{who}: every term keeps its id");

    // A link to a term still opens the same term, now with its fixed name.
    let invoice = api.term_by_word(&list_id, "Invoice").await.unwrap();
    assert_eq!(id_of(&invoice), invoice_id);
    assert_eq!(text(&invoice, "concept_id"), "invoice");
    assert_eq!(text(&invoice, "notation"), "quickbooks.invoice");
    assert_eq!(count(&invoice["alt_labels"]), 0, "{who}: no other names yet");

    // Promotion changes no status.
    assert_eq!(
        text(&invoice, "lifecycle_status_id"),
        conexus::LIFECYCLE_PUBLISHED_ID,
        "{who}: a published term stays published"
    );
    let account = api.term_by_word(&list_id, "Account").await.unwrap();
    assert_eq!(
        text(&account, "lifecycle_status_id"),
        conexus::LIFECYCLE_DRAFT_ID,
        "{who}: a draft term stays a draft"
    );
    assert_eq!(
        text(&promoted, "lifecycle_status_id"),
        conexus::LIFECYCLE_DRAFT_ID,
        "{who}: and the list keeps its own status"
    );
}

/// Test 4. After promotion a version exists that records it, with the name
/// of whoever promoted.
async fn promotion_writes_a_version(api: &Api) {
    let who = api.name();
    let list_id = quickbooks_list(api).await;
    let list_versions_before = count(&api.versions(&list_id).await.unwrap());
    let account_id = id_of(&api.term_by_word(&list_id, "Account").await.unwrap());
    let account_versions_before = count(&api.versions(&account_id).await.unwrap());

    api.promote(&list_id, promotion(false)).await.unwrap();

    let versions = api.versions(&list_id).await.unwrap();
    assert_eq!(
        count(&versions),
        list_versions_before + 1,
        "{who}: promotion writes one version of the list"
    );
    let last = versions.as_array().unwrap().last().unwrap();
    assert_eq!(
        text(last, "user_id"),
        "Terry MacGregor",
        "{who}: the version says who promoted"
    );
    let state: Value = serde_json::from_str(&text(last, "state_json")).unwrap();
    assert_eq!(
        text(&state, "type"),
        "skos",
        "{who}: the version records the new type"
    );
    assert_eq!(text(&state, "namespace"), NAMESPACE);
    assert_eq!(text(&state, "prefix"), PREFIX);

    // Each term records what the promotion gave it.
    let versions = api.versions(&account_id).await.unwrap();
    assert_eq!(
        count(&versions),
        account_versions_before + 1,
        "{who}: promotion writes one version of each term"
    );
    let last = versions.as_array().unwrap().last().unwrap();
    assert_eq!(text(last, "user_id"), "Terry MacGregor");
    let state: Value = serde_json::from_str(&text(last, "state_json")).unwrap();
    assert_eq!(text(&state, "concept_id"), "account");

    // Putting the list back to an older version does not demote it.
    api.change_system(&list_id, json!({ "description": "Second line." }))
        .await
        .unwrap();
    api.restore(&list_id, 1).await.unwrap();
    let list = api.system(&list_id).await.unwrap();
    assert_eq!(
        text(&list, "description"),
        "The things QuickBooks keeps track of.",
        "{who}: the old description is back"
    );
    assert_eq!(
        text(&list, "type"),
        "skos",
        "{who}: and there is no way back down to a glossary"
    );
    assert_eq!(text(&list, "namespace"), NAMESPACE, "{who}: the namespace stays");
}

/// Test 5. Promoting a list a second time is refused.
async fn a_second_promotion_is_refused(api: &Api) {
    let who = api.name();
    let list_id = quickbooks_list(api).await;
    api.promote(&list_id, promotion(false)).await.unwrap();

    assert_eq!(
        api.promote(&list_id, promotion(false)).await,
        Err(Fault::Conflict),
        "{who}: a second promotion is a conflict"
    );
    assert_eq!(
        api.promote(&list_id, promotion(true)).await,
        Err(Fault::Conflict),
        "{who}: and so is a dry run of one"
    );
    // A different namespace does not get in that way either.
    let mut moved = promotion(false);
    moved["namespace"] = json!("https://example.com/elsewhere/");
    assert_eq!(
        api.promote(&list_id, moved).await,
        Err(Fault::Conflict),
        "{who}: the namespace cannot change after promotion"
    );
    assert_eq!(
        text(&api.system(&list_id).await.unwrap(), "namespace"),
        NAMESPACE,
        "{who}: the namespace is the first one"
    );
}

/// Test 6. A new term on a promoted list that comes with no concept id gets
/// the one Conexus suggests from its word.
async fn a_new_term_gets_the_suggested_concept_id(api: &Api) {
    let who = api.name();
    let list_id = quickbooks_list(api).await;
    api.promote(&list_id, promotion(false)).await.unwrap();

    let vendor = api
        .add_term(&list_id, "Vendor credit", "Money a vendor owes back to the business.")
        .await
        .unwrap();
    assert_eq!(
        text(&vendor, "concept_id"),
        "vendor_credit",
        "{who}: the suggested concept id comes from the word"
    );
    assert_eq!(
        text(&vendor, "notation"),
        "quickbooks.vendor_credit",
        "{who}: and the notation follows it"
    );

    // A caller may name its own.
    let named = api
        .add_term_with(
            &list_id,
            json!({
                "word": "Sales receipt",
                "definition": "Proof that a customer paid at the time of the sale.",
                "concept_id": "receipt",
                "alt_labels": ["Cash sale"],
            }),
        )
        .await
        .unwrap();
    assert_eq!(text(&named, "concept_id"), "receipt");
    assert_eq!(text(&named, "notation"), "quickbooks.receipt");
    assert_eq!(named["alt_labels"], json!(["Cash sale"]));

    // A word that cannot make a concept id needs the caller to send one.
    assert_eq!(
        api.add_term(&list_id, "1099 form", "A tax form for a contractor.").await,
        Err(Fault::Refused),
        "{who}: a concept id cannot start with a digit, so one must be sent"
    );
    let form = api
        .add_term_with(
            &list_id,
            json!({
                "word": "1099 form",
                "definition": "A tax form for a contractor.",
                "concept_id": "form_1099",
            }),
        )
        .await
        .unwrap();
    assert_eq!(text(&form, "concept_id"), "form_1099");

    // A concept id in the wrong form is refused, and one in use is a conflict.
    assert_eq!(
        api.add_term_with(
            &list_id,
            json!({ "word": "Bill", "definition": "What a vendor sends.", "concept_id": "Bill!" }),
        )
        .await,
        Err(Fault::Refused),
        "{who}: a concept id in the wrong form is refused"
    );
    assert_eq!(
        api.add_term_with(
            &list_id,
            json!({ "word": "Bill", "definition": "What a vendor sends.", "concept_id": "invoice" }),
        )
        .await,
        Err(Fault::Conflict),
        "{who}: a concept id another term has is a conflict"
    );
}

/// Test 7. The concept id of a deleted term cannot be used again.
async fn a_deleted_concept_id_is_never_used_again(api: &Api) {
    let who = api.name();
    let list_id = quickbooks_list(api).await;
    api.promote(&list_id, promotion(false)).await.unwrap();
    let invoice_id = id_of(&api.term_by_word(&list_id, "Invoice").await.unwrap());

    api.drop_term(&list_id, &invoice_id).await.unwrap();

    // Nobody may ask for it by name.
    assert_eq!(
        api.add_term_with(
            &list_id,
            json!({
                "word": "Sales invoice",
                "definition": "A bill for goods that were sold.",
                "concept_id": "invoice",
            }),
        )
        .await,
        Err(Fault::Conflict),
        "{who}: the concept id of a deleted term is refused"
    );

    // And Conexus does not hand it out again by itself. The same word comes
    // back as a new term, and gets a concept id of its own.
    let again = api
        .add_term(&list_id, "Invoice", "A bill that a business sends to a customer.")
        .await
        .unwrap();
    assert_ne!(id_of(&again), invoice_id, "{who}: this is a new term");
    assert_eq!(
        text(&again, "concept_id"),
        "invoice_2",
        "{who}: the suggestion steps past the id that was used"
    );

    // The deleted term itself can come back, and it keeps the id it had.
    api.drop_term(&list_id, &id_of(&again)).await.unwrap();
    let last = count(&api.versions(&invoice_id).await.unwrap()) as i64;
    api.restore(&invoice_id, last).await.unwrap();
    let back = api.term_by_word(&list_id, "Invoice").await.unwrap();
    assert_eq!(id_of(&back), invoice_id, "{who}: the first term is back");
    assert_eq!(
        text(&back, "concept_id"),
        "invoice",
        "{who}: with the concept id it always had"
    );
}

/// Test 8. The Turtle export parses with a standard RDF parser and has one
/// skos:Concept for each term.
async fn the_turtle_export_parses(api: &Api) {
    use oxrdf::vocab::rdf;
    use oxrdf::{NamedNodeRef, NamedOrBlankNode, Term, Triple};

    let who = api.name();
    let list_id = quickbooks_list(api).await;

    // A glossary has no SKOS file yet.
    assert_eq!(
        api.export_turtle(&list_id).await,
        Err(Fault::Conflict),
        "{who}: a list that is not promoted has no export"
    );

    api.promote(&list_id, promotion(false)).await.unwrap();
    let bank_id = id_of(&api.term_by_word(&list_id, "Bank transaction").await.unwrap());
    api.change_term(
        &list_id,
        &bank_id,
        json!({ "alt_labels": ["Bank feed line", "Downloaded transaction"] }),
    )
    .await
    .unwrap();
    // Text that would break a careless writer: quotes, a backslash, two lines.
    api.add_term_with(
        &list_id,
        json!({
            "word": "Memo",
            "definition": "A note on a transaction, such as \"paid in cash\".\nBack\\slash.",
        }),
    )
    .await
    .unwrap();

    let turtle = api.export_turtle(&list_id).await.unwrap();
    let triples: Vec<Triple> = oxttl::TurtleParser::new()
        .for_slice(turtle.as_bytes())
        .collect::<Result<_, _>>()
        .unwrap_or_else(|error| panic!("{who}: the export does not parse: {error}\n{turtle}"));

    let skos = |name: &str| format!("http://www.w3.org/2004/02/skos/core#{name}");
    let concept = skos("Concept");
    let concept_type = Term::from(NamedNodeRef::new(&concept).unwrap());
    let concepts: Vec<String> = triples
        .iter()
        .filter(|triple| triple.predicate == rdf::TYPE && triple.object == concept_type)
        .map(|triple| match &triple.subject {
            NamedOrBlankNode::NamedNode(node) => node.as_str().to_string(),
            other => panic!("{who}: a concept with no address: {other}"),
        })
        .collect();
    let terms = api.terms(&list_id).await.unwrap();
    assert_eq!(
        concepts.len(),
        count(&terms),
        "{who}: one skos:Concept for each term"
    );
    for term in terms.as_array().unwrap() {
        let address = format!("{NAMESPACE}{}", text(term, "concept_id"));
        assert!(
            concepts.contains(&address),
            "{who}: {} is in the file as {address}",
            text(term, "word")
        );
    }

    // What one triple says, as (address, SKOS word, value).
    let said = |subject: &str, predicate: &str| -> Vec<String> {
        triples
            .iter()
            .filter(|triple| {
                triple.subject.to_string() == format!("<{subject}>")
                    && triple.predicate.as_str() == skos(predicate)
            })
            .map(|triple| match &triple.object {
                Term::Literal(literal) => format!(
                    "{}@{}",
                    literal.value(),
                    literal.language().unwrap_or_default()
                ),
                Term::NamedNode(node) => node.as_str().to_string(),
                other => other.to_string(),
            })
            .collect()
    };

    // The list is the concept scheme, at the namespace itself.
    let scheme = skos("ConceptScheme");
    let scheme_type = Term::from(NamedNodeRef::new(&scheme).unwrap());
    assert!(
        triples.iter().any(|triple| triple.subject.to_string() == format!("<{NAMESPACE}>")
            && triple.predicate == rdf::TYPE
            && triple.object == scheme_type),
        "{who}: the list is a skos:ConceptScheme at its namespace"
    );
    assert_eq!(said(NAMESPACE, "prefLabel"), vec!["QuickBooks objects@en"]);
    assert_eq!(
        said(NAMESPACE, "definition"),
        vec!["The things QuickBooks keeps track of.@en"]
    );
    assert_eq!(
        said(NAMESPACE, "hasTopConcept").len(),
        count(&terms),
        "{who}: every term is a top concept, because the list is flat"
    );

    // One term, the way the plan shows it.
    let bank = format!("{NAMESPACE}bank_transaction");
    assert_eq!(said(&bank, "prefLabel"), vec!["Bank transaction@en"]);
    assert_eq!(
        said(&bank, "altLabel"),
        vec!["Bank feed line@en", "Downloaded transaction@en"]
    );
    assert_eq!(said(&bank, "notation"), vec!["quickbooks.bank_transaction@"]);
    assert_eq!(said(&bank, "inScheme"), vec![NAMESPACE]);
    assert_eq!(said(&bank, "topConceptOf"), vec![NAMESPACE]);
    assert_eq!(
        said(&bank, "definition"),
        vec!["One line that QuickBooks downloads from a connected bank or card account.@en"]
    );

    // The awkward text comes back out of the parser exactly as it went in.
    assert_eq!(
        said(&format!("{NAMESPACE}memo"), "definition"),
        vec!["A note on a transaction, such as \"paid in cash\".\nBack\\slash.@en"],
        "{who}: quotes, a backslash and a line break survive the trip"
    );
}

/// Every problem that blocks a promotion is named in the preview.
async fn promotion_problems(api: &Api) {
    let who = api.name();
    let list_id = quickbooks_list(api).await;
    let try_with = |namespace: &str, prefix: &str| {
        json!({
            "to": "skos",
            "namespace": namespace,
            "prefix": prefix,
            "dry_run": true,
        })
    };

    // The namespace: an absolute http or https address that ends in / or #.
    for bad in [
        "",
        "periscoped.io/vocab/quickbooks/",
        "ftp://periscoped.io/vocab/quickbooks/",
        "https://periscoped.io/vocab/quickbooks",
        "https://periscoped.io/my vocab/",
    ] {
        let preview = api.promote(&list_id, try_with(bad, PREFIX)).await.unwrap();
        assert_eq!(
            problem_kinds(&preview),
            vec!["bad_namespace"],
            "{who}: the namespace {bad:?} is a problem"
        );
    }
    let hash = api
        .promote(&list_id, try_with("https://periscoped.io/vocab/quickbooks#", PREFIX))
        .await
        .unwrap();
    assert_eq!(hash["can_promote"], true, "{who}: a namespace may end in #");

    // The prefix: lowercase letters, digits and underscores, a letter first.
    for bad in ["", "QuickBooks", "2books", "quick-books", "quick books"] {
        let preview = api.promote(&list_id, try_with(NAMESPACE, bad)).await.unwrap();
        assert_eq!(
            problem_kinds(&preview),
            vec!["bad_prefix"],
            "{who}: the prefix {bad:?} is a problem"
        );
    }

    // A concept id the caller chose is held to the same rule.
    let account_id = id_of(&api.term_by_word(&list_id, "Account").await.unwrap());
    let mut chosen = try_with(NAMESPACE, PREFIX);
    chosen["concept_ids"] = json!({ account_id.clone(): "Chart Of Accounts" });
    let preview = api.promote(&list_id, chosen).await.unwrap();
    assert_eq!(
        problem_kinds(&preview),
        vec!["bad_concept_id"],
        "{who}: a concept id in the wrong form is a problem"
    );
    assert_eq!(
        preview["problems"][0]["item_ids"],
        json!([account_id]),
        "{who}: and the problem names the term"
    );

    // Two terms with the same word, apart from capital letters. They make the
    // same concept id too, so the preview names both problems.
    api.add_term(&list_id, "account", "The same word, in lowercase.")
        .await
        .unwrap();
    let preview = api.promote(&list_id, try_with(NAMESPACE, PREFIX)).await.unwrap();
    let kinds = problem_kinds(&preview);
    assert!(
        kinds.contains(&"same_word".to_string()) && kinds.contains(&"same_concept_id".to_string()),
        "{who}: the same word twice is named, got {kinds:?}"
    );
    let same_word = preview["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|problem| text(problem, "kind") == "same_word")
        .unwrap();
    assert_eq!(count(&same_word["item_ids"]), 2, "{who}: both terms are named");

    // Only a glossary is promoted, only to a SKOS list, and a
    // SKOS list is never made any other way.
    let mut sideways = promotion(true);
    sideways["to"] = json!("ontology");
    assert_eq!(
        api.promote(&list_id, sideways).await,
        Err(Fault::Refused),
        "{who}: the only promotion is to a SKOS list"
    );
    let tree = api.make_system("Parts model", "", "ontology").await.unwrap();
    assert_eq!(
        api.promote(&id_of(&tree), promotion(true)).await,
        Err(Fault::Conflict),
        "{who}: a system that is not a glossary cannot be promoted"
    );
    assert_eq!(
        api.promote("00000000-0000-4000-8000-999999999999", promotion(true)).await,
        Err(Fault::NotFound),
        "{who}: an unknown list is not found"
    );
    assert_eq!(
        api.make_system("Straight in", "", "skos").await,
        Err(Fault::Refused),
        "{who}: a SKOS list is made by promotion and no other way"
    );

    // Two lists cannot share one namespace.
    let other = api.make_system("Other list", "", "glossary").await.unwrap();
    api.promote(&id_of(&other), promotion(false)).await.unwrap();
    let preview = api
        .promote(&id_of(&tree_as_list(api).await), promotion(true))
        .await
        .unwrap();
    assert_eq!(
        problem_kinds(&preview),
        vec!["bad_namespace"],
        "{who}: a namespace another list has is a problem"
    );
}

/// One more empty glossary, for a check that needs a second list.
async fn tree_as_list(api: &Api) -> Value {
    api.make_system("Third list", "", "glossary").await.unwrap()
}

/// What holds on a SKOS list after promotion: the concept id is
/// fixed, other names follow their rule, and a glossary has none of it.
async fn vocabulary_rules(api: &Api) {
    let who = api.name();
    let list_id = quickbooks_list(api).await;
    let account_id = id_of(&api.term_by_word(&list_id, "Account").await.unwrap());

    // Before promotion a term has no concept id, and cannot be given the
    // fields that only a SKOS list has.
    let account = api.term_by_word(&list_id, "Account").await.unwrap();
    assert!(account["concept_id"].is_null(), "{who}: no concept id on a glossary");
    assert!(account["notation"].is_null(), "{who}: and no notation");
    assert_eq!(account["alt_labels"], json!([]), "{who}: and no other names");
    assert_eq!(
        api.change_term(&list_id, &account_id, json!({ "alt_labels": ["Ledger account"] }))
            .await,
        Err(Fault::Conflict),
        "{who}: other names need a SKOS list"
    );
    assert!(
        api.system(&list_id).await.unwrap()["namespace"].is_null(),
        "{who}: a glossary has no namespace"
    );

    api.promote(&list_id, promotion(false)).await.unwrap();

    // The concept id is fixed.
    assert_eq!(
        api.change_term(&list_id, &account_id, json!({ "concept_id": "ledger_account" }))
            .await,
        Err(Fault::Conflict),
        "{who}: a concept id cannot change"
    );
    // Changing the word does not move it either.
    let renamed = api
        .change_term(&list_id, &account_id, json!({ "word": "Ledger account" }))
        .await
        .unwrap();
    assert_eq!(
        text(&renamed, "concept_id"),
        "account",
        "{who}: a new word keeps the old concept id"
    );

    // Other names: saved as a whole list, with repeats kept once.
    let named = api
        .change_term(
            &list_id,
            &account_id,
            json!({ "alt_labels": ["Account", " GL account ", "gl account"] }),
        )
        .await
        .unwrap();
    assert_eq!(
        named["alt_labels"],
        json!(["Account", "GL account"]),
        "{who}: other names are tidied and a repeat is kept once"
    );

    // Another name may not repeat the word of its own term.
    assert_eq!(
        api.change_term(&list_id, &account_id, json!({ "alt_labels": ["ledger account"] }))
            .await,
        Err(Fault::Conflict),
        "{who}: another name may not repeat the word of its own term"
    );
    // Or the word of another term in the list.
    assert_eq!(
        api.change_term(&list_id, &account_id, json!({ "alt_labels": ["Invoice"] }))
            .await,
        Err(Fault::Conflict),
        "{who}: another name may not repeat the word of another term"
    );
    // And the rule holds from the other side: a word may not become
    // something that is already another name.
    assert_eq!(
        api.add_term(&list_id, "GL account", "A second meaning.").await,
        Err(Fault::Conflict),
        "{who}: a new word may not repeat another name"
    );
    let invoice_id = id_of(&api.term_by_word(&list_id, "Invoice").await.unwrap());
    assert_eq!(
        api.change_term(&list_id, &invoice_id, json!({ "word": "Account" })).await,
        Err(Fault::Conflict),
        "{who}: and neither may a changed word"
    );
    // Blank is not a name.
    assert_eq!(
        api.change_term(&list_id, &account_id, json!({ "alt_labels": ["  "] })).await,
        Err(Fault::Refused),
        "{who}: a blank other name is refused"
    );
    let too_many: Vec<String> = (0..21).map(|n| format!("Name {n}")).collect();
    assert_eq!(
        api.change_term(&list_id, &account_id, json!({ "alt_labels": too_many })).await,
        Err(Fault::Refused),
        "{who}: more other names than a term holds is refused"
    );

    // The notation starts as prefix.concept_id, can be changed, and can be
    // taken off.
    let coded = api
        .change_term(&list_id, &account_id, json!({ "notation": "QB-ACC" }))
        .await
        .unwrap();
    assert_eq!(text(&coded, "notation"), "QB-ACC");
    let bare = api
        .change_term(&list_id, &account_id, json!({ "notation": "" }))
        .await
        .unwrap();
    assert!(bare["notation"].is_null(), "{who}: a blank notation takes it off");

    // History works as before, and a restore never moves the concept id.
    api.restore(&account_id, 1).await.unwrap();
    let back = api.term_by_word(&list_id, "Account").await.unwrap();
    assert_eq!(id_of(&back), account_id, "{who}: the first word is back");
    assert_eq!(
        text(&back, "concept_id"),
        "account",
        "{who}: a restore to before promotion keeps the concept id"
    );
    assert_eq!(
        back["alt_labels"],
        json!([]),
        "{who}: that version had no other names, so the term has none again"
    );

    // Everything a refusal was asked to do, it did not do.
    assert_eq!(
        words(&api.terms(&list_id).await.unwrap()),
        vec!["Account", "Bank transaction", "Invoice"],
        "{who}: the refusals left no half written term"
    );
}
