//! Conexus: a local knowledge-based system library.
//! The first knowledge type is a terms list. The second is a concept scheme,
//! after W3C SKOS.

pub mod error;
pub mod extract;
pub mod ffi;
pub mod http;
pub mod models;
pub mod report;
pub mod skos;
pub mod store;

pub use error::{ConexusError, Result};
pub use extract::{Candidate, ProviderConfig, PROVIDERS};
pub use models::{
    Concept, ConceptChange, ConceptNode, KnowledgeBasedSystem, LifecycleStatus, Term, TestData,
    VersionRow, LIFECYCLE_DEPRECATION_ID, LIFECYCLE_DRAFT_ID, LIFECYCLE_PUBLISHED_ID,
    TYPE_CONCEPT_SCHEME, TYPE_TERMS_LIST,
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
        assert_eq!(conexus.schema_version().unwrap(), 6);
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
            .create_system("Glossary", "What we call things.", TYPE_TERMS_LIST, "en", LIFECYCLE_DRAFT_ID, Some("tester"))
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
            .create_system("Other", "", "taxonomy", "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let rejected = conexus.create_term(&other.id, "Car", "Should fail.", LIFECYCLE_DRAFT_ID, None);
        assert!(matches!(rejected, Err(ConexusError::NotTermsList)));
    }

    #[test]
    fn system_rename_and_delete() {
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Old", "", TYPE_TERMS_LIST, "en", LIFECYCLE_DRAFT_ID, None)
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
            .create_system("A", "", TYPE_TERMS_LIST, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let b = conexus
            .create_system("B", "", TYPE_TERMS_LIST, "en", LIFECYCLE_DRAFT_ID, None)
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
        assert_eq!(conexus.schema_version().unwrap(), 6);
    }

    #[test]
    fn restore_term_from_earlier_version() {
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Glossary", "What we call things.", TYPE_TERMS_LIST, "en", LIFECYCLE_DRAFT_ID, Some("tester"))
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
        assert!(overview.contains("terms-list"));
        assert!(overview.contains("Test terms"));
    }
}
