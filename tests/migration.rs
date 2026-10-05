//! An old database file must open in a new Conexus with nothing lost.
//!
//! This is the one test that writes SQL itself, and only to lay down the file
//! an older release wrote. The fixture is a dump of a real database made by
//! v0.1.0, not a guess at one. Everything after that goes through the library.

use conexus::{Conexus, LIFECYCLE_DRAFT_ID, TYPE_CONCEPT_SCHEME};

const V0_1_0: &str = include_str!("fixtures/v0.1.0.sql");

#[test]
fn a_v0_1_0_database_moves_forward_with_nothing_lost() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("old.sqlite");
    rusqlite::Connection::open(&path)
        .expect("open")
        .execute_batch(V0_1_0)
        .expect("lay down the old file");

    let db = Conexus::open_path(&path).expect("an old file opens");
    assert_eq!(db.schema_version().unwrap(), 6, "it moved forward");

    let systems = db.list_systems().unwrap();
    assert_eq!(systems.len(), 1);
    let glossary = &systems[0];
    assert_eq!(glossary.knowledge_based_system_name, "Glossary terms");
    assert!(glossary.levels.is_empty(), "a terms list has no levels");

    let terms = db.list_terms(&glossary.id).unwrap();
    let words: Vec<_> = terms.iter().map(|t| t.word.as_str()).collect();
    assert_eq!(words, ["Car", "Tire"], "every term is still there");
    assert_eq!(
        db.list_versions(&terms[0].id).unwrap()[0].user_id.as_deref(),
        Some("Terry MacGregor"),
        "history is still there"
    );

    // An old system version reads back, though it was written before levels.
    db.restore_version(&glossary.id, 1, None).unwrap();

    // And the same file now takes the new type.
    let scheme = db
        .create_system("Product", "", TYPE_CONCEPT_SCHEME, "en", LIFECYCLE_DRAFT_ID, None)
        .unwrap();
    db.create_concept(&scheme.id, "Blog", &[], "", None, LIFECYCLE_DRAFT_ID, None)
        .unwrap();
    assert_eq!(db.list_concepts(&scheme.id).unwrap().len(), 1);

    // Opening it again does nothing more.
    drop(db);
    let again = Conexus::open_path(&path).unwrap();
    assert_eq!(again.schema_version().unwrap(), 6);
    assert_eq!(again.list_systems().unwrap().len(), 2);
}
