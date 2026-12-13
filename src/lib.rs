//! Conexus: a local knowledge-based system library.
//! The first knowledge type is a glossary. A glossary with a tree is a
//! taxonomy. Each of them can be promoted to a SKOS list.

pub mod error;
pub mod extract;
pub mod ffi;
pub mod http;
pub mod models;
pub mod report;
pub mod store;
pub mod vocabulary;

pub use error::{ConexusError, Result};
pub use extract::{Candidate, ProviderConfig, PROVIDERS};
pub use models::{
    KnowledgeBasedSystem, LifecycleStatus, NewTerm, PromotionPreview, PromotionProblem,
    PromotionRequest, ProposedConcept, Term, TermPatch, TestData, VersionRow,
    LIFECYCLE_DEPRECATION_ID, LIFECYCLE_DRAFT_ID, LIFECYCLE_PUBLISHED_ID,
    TYPE_SKOS, TYPE_GLOSSARY,
};
pub use report::{ReportFragment, ReportHeader, ReportInfo, ReportOutput, ReportScope, REPORTS};
pub use store::{default_db_path, Conexus};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{LIFECYCLE_DEPRECATION, LIFECYCLE_DRAFT, LIFECYCLE_PUBLISHED};

    fn open_temp() -> (Conexus, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("conexus.sqlite");
        let conexus = Conexus::open_path(&path).expect("open");
        conexus.seed_lookups().expect("lookups");
        (conexus, dir)
    }

    #[test]
    fn creates_database_and_schema() {
        let (conexus, _dir) = open_temp();
        assert_eq!(conexus.schema_version().unwrap(), 10);
        let statuses = conexus.list_lifecycle_statuses().unwrap();
        let names: Vec<_> = statuses
            .iter()
            .map(|s| s.lifecycle_status_name.as_str())
            .collect();
        assert!(names.contains(&LIFECYCLE_DRAFT));
        assert!(names.contains(&LIFECYCLE_PUBLISHED));
        assert!(names.contains(&LIFECYCLE_DEPRECATION));
    }

    #[test]
    fn seed_and_clear_test_data() {
        let (conexus, _dir) = open_temp();
        let seeded = conexus.seed_test_data().unwrap();
        let terms = conexus.list_terms(&seeded.system_id).unwrap();
        assert_eq!(terms.len(), 3);
        conexus.clear_test_data().unwrap();
        assert!(conexus.list_systems().unwrap().is_empty());
        assert_eq!(conexus.list_lifecycle_statuses().unwrap().len(), 3);
        conexus.clear_lookups().unwrap();
        assert!(conexus.list_lifecycle_statuses().unwrap().is_empty());
    }

    #[test]
    fn sprint_loop_car_engine_tire() {
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Glossary", "What we call things.", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, Some("tester"))
            .unwrap();

        let car = conexus
            .create_term(
                &system.id,
                "Car",
                "A road vehicle with four wheels that carries people.",
                LIFECYCLE_PUBLISHED_ID,
                Some("tester"),
            )
            .unwrap();
        let engine = conexus
            .create_term(
                &system.id,
                "Engine",
                "The machine that makes a car move.",
                LIFECYCLE_PUBLISHED_ID,
                Some("tester"),
            )
            .unwrap();
        let tire = conexus
            .create_term(
                &system.id,
                "Tire",
                "The rubber covering on a wheel that meets the road.",
                LIFECYCLE_PUBLISHED_ID,
                Some("tester"),
            )
            .unwrap();

        let listed = conexus.list_terms(&system.id).unwrap();
        assert_eq!(listed.len(), 3);
        assert_eq!(
            conexus.get_term(&system.id, &car.id).unwrap().definition,
            "A road vehicle with four wheels that carries people."
        );

        let updated = conexus
            .update_term(
                &system.id,
                &tire.id,
                None,
                Some("A rubber wheel covering that meets the road."),
                None,
                None,
            )
            .unwrap();
        assert_eq!(
            updated.definition,
            "A rubber wheel covering that meets the road."
        );
        assert_eq!(
            conexus.get_term(&system.id, &tire.id).unwrap().definition,
            "A rubber wheel covering that meets the road."
        );

        conexus.delete_term(&system.id, &engine.id, None).unwrap();
        let after_delete = conexus.list_terms(&system.id).unwrap();
        assert_eq!(after_delete.len(), 2);
        assert!(conexus.get_term(&system.id, &engine.id).is_err());

        let by_word = conexus.get_term_by_word(&system.id, "Car").unwrap();
        assert_eq!(by_word.id, car.id);
        assert!(conexus.get_term_by_word(&system.id, "Engine").is_err());

        assert!(conexus.latest_version_number(&system.id).unwrap() >= 1);
        assert!(conexus.latest_version_number(&car.id).unwrap() >= 1);
        assert!(conexus.latest_version_number(&tire.id).unwrap() >= 2);

        let other = conexus
            .create_system("Other", "", "ontology", "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let rejected = conexus.create_term(&other.id, "Car", "Should fail.", LIFECYCLE_DRAFT_ID, None);
        assert!(matches!(rejected, Err(ConexusError::NotGlossary)));
    }

    #[test]
    fn system_rename_and_delete() {
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Old", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let renamed = conexus
            .update_system(&system.id, Some("New"), None, None, None, None, Some("tester"))
            .unwrap();
        assert_eq!(renamed.knowledge_based_system_name, "New");
        conexus.delete_system(&system.id).unwrap();
        assert!(matches!(
            conexus.get_system(&system.id),
            Err(ConexusError::NotFound)
        ));
    }

    #[test]
    fn lookup_stays_inside_one_system() {
        let (conexus, _dir) = open_temp();
        let a = conexus
            .create_system("A", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let b = conexus
            .create_system("B", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        conexus
            .create_term(&a.id, "Car", "From A.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        conexus
            .create_term(&b.id, "Car", "From B.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        assert_eq!(
            conexus.get_term_by_word(&a.id, "Car").unwrap().definition,
            "From A."
        );
        assert_eq!(
            conexus.get_term_by_word(&b.id, "Car").unwrap().definition,
            "From B."
        );
    }

    #[test]
    fn override_path_is_used() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("custom").join("store.sqlite");
        let conexus = Conexus::open_path(&path).unwrap();
        conexus.seed_lookups().unwrap();
        assert!(path.exists());
        assert_eq!(conexus.schema_version().unwrap(), 10);
    }

    /// An archived list is not deleted. It keeps its terms, and a restore
    /// brings it back as it was.
    #[test]
    fn an_archived_list_keeps_its_terms_and_can_be_restored() {
        let dir = tempfile::tempdir().unwrap();
        let conexus = Conexus::open_path(dir.path().join("t.sqlite")).unwrap();
        conexus.seed_lookups().unwrap();
        let list = conexus
            .create_system("Car parts", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, Some("tester"))
            .unwrap();
        conexus
            .create_term(&list.id, "Tire", "The rubber ring on a wheel.", LIFECYCLE_DRAFT_ID, Some("tester"))
            .unwrap();
        assert!(!list.archived);

        let away = conexus
            .set_system_archived(&list.id, true, Some("tester"))
            .unwrap();
        assert!(away.archived);
        assert!(conexus.get_system(&list.id).unwrap().archived);
        assert_eq!(conexus.list_terms(&list.id).unwrap().len(), 1);

        let back = conexus
            .set_system_archived(&list.id, false, Some("tester"))
            .unwrap();
        assert!(!back.archived);
        assert_eq!(conexus.list_terms(&list.id).unwrap().len(), 1);
    }

    /// A database from before the glossary got its name holds the old type
    /// id. Opening it moves the list and its saved versions to the new id.
    #[test]
    fn old_type_id_is_moved_to_glossary_when_a_database_opens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sqlite");
        let id = {
            let conexus = Conexus::open_path(&path).unwrap();
            conexus.seed_lookups().unwrap();
            let system = conexus
                .create_system("Old", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
                .unwrap();
            // Put the database back to how it was before the rename.
            conexus
                .conn
                .execute_batch(
                    r#"
UPDATE knowledge_based_system SET type = 'terms-list';
UPDATE version SET state_json = replace(state_json, '"type":"glossary"', '"type":"terms-list"');
DROP INDEX term_parent_id;
ALTER TABLE term DROP COLUMN parent_id;
ALTER TABLE knowledge_based_system DROP COLUMN archived;
DELETE FROM schema_migrations WHERE version >= 7;
"#,
                )
                .unwrap();
            system.id
        };
        let conexus = Conexus::open_path(&path).unwrap();
        assert_eq!(conexus.schema_version().unwrap(), 10);
        assert_eq!(conexus.get_system(&id).unwrap().system_type, TYPE_GLOSSARY);
        let versions = conexus.list_versions(&id).unwrap();
        assert!(!versions.is_empty());
        assert!(versions.iter().all(|v| v.state_json.contains(r#""type":"glossary""#)));
    }

    /// A database from before the promoted type was called SKOS holds the old
    /// type id. Opening it moves the list and its saved versions to the new id.
    #[test]
    fn old_skos_type_id_is_moved_when_a_database_opens() {
        use crate::models::{PromotionRequest, TYPE_SKOS};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sqlite");
        let id = {
            let conexus = Conexus::open_path(&path).unwrap();
            conexus.seed_lookups().unwrap();
            let system = conexus
                .create_system("Old", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
                .unwrap();
            conexus
                .promote_to_skos(
                    &system.id,
                    &PromotionRequest {
                        namespace: "https://example.com/vocab/old/".into(),
                        prefix: "old".into(),
                        ..PromotionRequest::default()
                    },
                    None,
                )
                .unwrap();
            // Put the database back to how it was before the rename.
            conexus
                .conn
                .execute_batch(
                    r#"
UPDATE knowledge_based_system SET type = 'controlled-vocabulary';
UPDATE version SET state_json = replace(state_json, '"type":"skos"', '"type":"controlled-vocabulary"');
ALTER TABLE knowledge_based_system DROP COLUMN archived;
DELETE FROM schema_migrations WHERE version >= 9;
"#,
                )
                .unwrap();
            system.id
        };
        let conexus = Conexus::open_path(&path).unwrap();
        assert_eq!(conexus.schema_version().unwrap(), 10);
        assert_eq!(conexus.get_system(&id).unwrap().system_type, TYPE_SKOS);
        let versions = conexus.list_versions(&id).unwrap();
        assert!(versions.iter().all(|v| !v.state_json.contains("controlled-vocabulary")));
    }

    /// A caller that still sends the old id gets a glossary.
    #[test]
    fn old_type_id_still_makes_a_glossary() {
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Old caller", "", "terms-list", "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        assert_eq!(system.system_type, TYPE_GLOSSARY);
    }

    /// A thesaurus is made directly, holds terms, and keeps its type when a
    /// term gets a parent.
    #[test]
    fn a_thesaurus_is_made_directly_and_keeps_its_type() {
        use crate::models::{TermPatch, TYPE_THESAURUS};
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Car words", "", TYPE_THESAURUS, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        assert_eq!(system.system_type, TYPE_THESAURUS);
        let car = conexus
            .create_term(&system.id, "Car", "A road vehicle.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let engine = conexus
            .create_term(&system.id, "Engine", "Makes the power.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        conexus
            .update_term_with(
                &system.id,
                &engine.id,
                &TermPatch { parent_id: Some(car.id.clone()), ..TermPatch::default() },
                None,
            )
            .unwrap();
        assert_eq!(conexus.get_system(&system.id).unwrap().system_type, TYPE_THESAURUS);

        // A thesaurus holds the other words people use for a term.
        let named = conexus
            .update_term_with(
                &system.id,
                &car.id,
                &TermPatch {
                    alt_labels: Some(vec!["Automobile".to_string()]),
                    ..TermPatch::default()
                },
                None,
            )
            .unwrap();
        assert_eq!(named.alt_labels, vec!["Automobile".to_string()]);
    }

    /// A glossary becomes a taxonomy when the first term gets a parent, and
    /// goes back to a glossary when the last parent is taken off.
    #[test]
    fn a_parent_makes_a_glossary_a_taxonomy_and_back() {
        use crate::models::{TermPatch, TYPE_TAXONOMY};
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Car parts", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let car = conexus
            .create_term(&system.id, "Car", "A road vehicle.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let engine = conexus
            .create_term(&system.id, "Engine", "Makes the power.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let piston = conexus
            .create_term(&system.id, "Piston", "Moves in the engine.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let below = |term: &str, parent: &str| {
            conexus.update_term_with(
                &system.id,
                term,
                &TermPatch { parent_id: Some(parent.to_string()), ..TermPatch::default() },
                None,
            )
        };

        let moved = below(&engine.id, &car.id).unwrap();
        assert_eq!(moved.parent_id.as_deref(), Some(car.id.as_str()));
        assert_eq!(conexus.get_system(&system.id).unwrap().system_type, TYPE_TAXONOMY);
        below(&piston.id, &engine.id).unwrap();

        // No circle, no term below itself, no parent from nowhere.
        assert!(below(&car.id, &piston.id).is_err());
        assert!(below(&car.id, &car.id).is_err());
        assert!(below(&car.id, "no-such-term").is_err());

        // A deleted term gives its children to its own parent.
        conexus.delete_term(&system.id, &engine.id, None).unwrap();
        let piston = conexus.get_term(&system.id, &piston.id).unwrap();
        assert_eq!(piston.parent_id.as_deref(), Some(car.id.as_str()));
        assert_eq!(conexus.get_system(&system.id).unwrap().system_type, TYPE_TAXONOMY);

        // Blank takes the parent off. The last one off makes a glossary again.
        below(&piston.id, "").unwrap();
        assert_eq!(conexus.get_system(&system.id).unwrap().system_type, TYPE_GLOSSARY);
    }

    /// A taxonomy is promoted the same way a glossary is. The tree stays, and
    /// the SKOS file names the parent as the broader concept.
    #[test]
    fn a_promoted_taxonomy_keeps_its_tree() {
        use crate::models::{NewTerm, PromotionRequest, TYPE_SKOS, TYPE_TAXONOMY};
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Car parts", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let car = conexus
            .create_term(&system.id, "Car", "A road vehicle.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        conexus
            .create_term_with(
                &system.id,
                &NewTerm {
                    word: "Engine".into(),
                    definition: "Makes the power.".into(),
                    parent_id: Some(car.id.clone()),
                    ..NewTerm::default()
                },
                None,
            )
            .unwrap();
        assert_eq!(conexus.get_system(&system.id).unwrap().system_type, TYPE_TAXONOMY);
        assert!(conexus
            .create_system("Direct", "", TYPE_TAXONOMY, "en", LIFECYCLE_DRAFT_ID, None)
            .is_err());

        let promoted = conexus
            .promote_to_skos(
                &system.id,
                &PromotionRequest {
                    namespace: "https://example.com/vocab/car/".into(),
                    prefix: "car".into(),
                    ..PromotionRequest::default()
                },
                None,
            )
            .unwrap();
        assert_eq!(promoted.system_type, TYPE_SKOS);
        let turtle = conexus.export_turtle(&system.id).unwrap();
        assert!(turtle.contains("skos:broader car:car"), "{turtle}");
        assert!(turtle.contains("skos:hasTopConcept car:car .") || turtle.contains("skos:hasTopConcept car:car\n"), "{turtle}");
        assert!(!turtle.contains("car:engine a skos:Concept ;\n    skos:inScheme car: ;\n    skos:topConceptOf"), "{turtle}");
    }

    #[test]
    fn restore_term_from_earlier_version() {
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Glossary", "What we call things.", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, Some("tester"))
            .unwrap();
        let tire = conexus
            .create_term(&system.id, "Tire", "Original.", LIFECYCLE_PUBLISHED_ID, None)
            .unwrap();
        conexus
            .update_term(
                &system.id,
                &tire.id,
                None,
                Some("Changed."),
                None,
                None,
            )
            .unwrap();
        assert_eq!(
            conexus.get_term(&system.id, &tire.id).unwrap().definition,
            "Changed."
        );
        conexus.restore_version(&tire.id, 1, None).unwrap();
        assert_eq!(
            conexus.get_term(&system.id, &tire.id).unwrap().definition,
            "Original."
        );
        assert!(conexus.latest_version_number(&tire.id).unwrap() >= 3);
    }

    #[test]
    fn terms_report_omits_deleted_engine() {
        let (conexus, _dir) = open_temp();
        let seeded = conexus.seed_test_data().unwrap();
        conexus
            .delete_term(&seeded.system_id, &seeded.engine_id, None)
            .unwrap();
        let html = conexus
            .terms_report_html(
                &seeded.system_id,
                &crate::report::ReportHeader {
                    project_name: "Conexus".into(),
                    logo_src: None,
                },
            )
            .unwrap();
        assert!(html.contains("Car"));
        assert!(html.contains("Tire"));
        assert!(!html.contains("Engine"));
        let overview = conexus
            .overview_report_html(&crate::report::ReportHeader {
                project_name: "Conexus".into(),
                logo_src: None,
            })
            .unwrap();
        assert!(overview.contains("glossary"));
        assert!(overview.contains("Test terms"));
    }
}
