//! Conexus: a local knowledge-based system library.
//! The first knowledge type is a glossary. A glossary with a tree is a
//! taxonomy. Each of them can be promoted to a SKOS list.

pub mod dictionary;
pub mod error;
pub mod extract;
pub mod ffi;
pub mod http;
pub mod models;
pub mod report;
pub mod store;
pub mod vocabulary;

pub use dictionary::{
    connector_by_id, open_connector, ConnectorInfo, DictionaryConnector, DictionaryEntry,
    PersonalConnector, Sense, SourceKind, SourceReference, SourceStorage, WiktionaryConnector,
    CONNECTORS, CONNECTOR_PERSONAL, CONNECTOR_WIKTIONARY,
};
pub use error::{ConexusError, Result};
pub use extract::{Candidate, ProviderConfig, PROVIDERS};
pub use models::{
    Author, KnowledgeBasedSystem, LifecycleStatus, NewTerm, PromotionPreview, PromotionProblem,
    PromotionRequest, ProposedConcept, SearchHit, StoredDictionaryEntry, Term, TermPatch,
    TestData, VersionRow, AUTHOR_ORGANIZATION, AUTHOR_PERSON, AUTHOR_STANDARDS_BODY,
    LIFECYCLE_DEPRECATION_ID, LIFECYCLE_DRAFT_ID, LIFECYCLE_PUBLISHED_ID, ORIGIN_EXTERNAL,
    ORIGIN_INTERNAL, TYPE_GLOSSARY, TYPE_SKOS,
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
        assert_eq!(conexus.schema_version().unwrap(), 13);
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
                "A wheeled vehicle that moves independently, with at least three wheels, powered mechanically, steered by a driver and mostly for personal transportation.",
                LIFECYCLE_PUBLISHED_ID,
                Some("tester"),
            )
            .unwrap();
        let engine = conexus
            .create_term(
                &system.id,
                "Engine",
                "A complex mechanical device which converts energy into useful motion or physical effects.",
                LIFECYCLE_PUBLISHED_ID,
                Some("tester"),
            )
            .unwrap();
        let tire = conexus
            .create_term(
                &system.id,
                "Tire",
                "The rubber covering on a wheel.",
                LIFECYCLE_PUBLISHED_ID,
                Some("tester"),
            )
            .unwrap();

        let listed = conexus.list_terms(&system.id).unwrap();
        assert_eq!(listed.len(), 3);
        assert_eq!(
            conexus.get_term(&system.id, &car.id).unwrap().definition,
            "A wheeled vehicle that moves independently, with at least three wheels, powered mechanically, steered by a driver and mostly for personal transportation."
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
        assert_eq!(conexus.schema_version().unwrap(), 13);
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
DROP TABLE taxonomy_parent;
DROP TABLE strategy_choice;
ALTER TABLE knowledge_based_system DROP COLUMN glossary_id;
ALTER TABLE knowledge_based_system DROP COLUMN taxonomy_hierarchy_strategy;
DROP TABLE IF EXISTS dictionary_entry;
DROP TABLE IF EXISTS glossary_connector;
DROP TABLE IF EXISTS author;
ALTER TABLE knowledge_based_system DROP COLUMN origin;
ALTER TABLE knowledge_based_system DROP COLUMN author_id;
ALTER TABLE knowledge_based_system DROP COLUMN source_url;
ALTER TABLE knowledge_based_system DROP COLUMN source_publisher;
ALTER TABLE knowledge_based_system DROP COLUMN source_reference;
DELETE FROM schema_migrations WHERE version >= 7;
"#,
                )
                .unwrap();
            system.id
        };
        let conexus = Conexus::open_path(&path).unwrap();
        assert_eq!(conexus.schema_version().unwrap(), 13);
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
DROP TABLE taxonomy_parent;
DROP TABLE strategy_choice;
ALTER TABLE knowledge_based_system DROP COLUMN glossary_id;
ALTER TABLE knowledge_based_system DROP COLUMN taxonomy_hierarchy_strategy;
DROP TABLE IF EXISTS dictionary_entry;
DROP TABLE IF EXISTS glossary_connector;
DROP TABLE IF EXISTS author;
ALTER TABLE knowledge_based_system DROP COLUMN origin;
ALTER TABLE knowledge_based_system DROP COLUMN author_id;
ALTER TABLE knowledge_based_system DROP COLUMN source_url;
ALTER TABLE knowledge_based_system DROP COLUMN source_publisher;
ALTER TABLE knowledge_based_system DROP COLUMN source_reference;
DELETE FROM schema_migrations WHERE version >= 9;
"#,
                )
                .unwrap();
            system.id
        };
        let conexus = Conexus::open_path(&path).unwrap();
        assert_eq!(conexus.schema_version().unwrap(), 13);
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

    /// A taxonomy is its own object. It points at a glossary, it has one
    /// sentence that says its grouping rule, and it has its own tree. One
    /// glossary can have many taxonomies.
    #[test]
    fn one_glossary_has_many_taxonomies_each_with_its_own_tree() {
        use crate::models::{TermPatch, TYPE_TAXONOMY};
        let (conexus, _dir) = open_temp();
        let glossary = conexus
            .create_system("Car parts", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let term = |word: &str| {
            conexus
                .create_term(&glossary.id, word, "A part.", LIFECYCLE_DRAFT_ID, None)
                .unwrap()
        };
        let (car, engine, piston) = (term("Car"), term("Engine"), term("Piston"));
        let below = |list: &str, term: &str, parent: &str| {
            conexus.update_term_with(
                list,
                term,
                &TermPatch { parent_id: Some(parent.to_string()), ..TermPatch::default() },
                None,
            )
        };

        // A glossary has no tree, and it stays a glossary.
        assert!(below(&glossary.id, &engine.id, &car.id).is_err());
        assert_eq!(conexus.get_system(&glossary.id).unwrap().system_type, TYPE_GLOSSARY);

        // A taxonomy needs a glossary and a strategy sentence.
        let make = |name: &str, glossary_id: &str, strategy: &str| {
            conexus.create_taxonomy(name, "", glossary_id, strategy, LIFECYCLE_DRAFT_ID, None)
        };
        assert!(make("No rule", &glossary.id, " ").is_err());
        assert!(make("No glossary", "no-such-list", "Terms are grouped by function.").is_err());
        assert!(conexus
            .create_system("Direct", "", TYPE_TAXONOMY, "en", LIFECYCLE_DRAFT_ID, None)
            .is_err());
        let by_function = make(
            "By function",
            &glossary.id,
            "Terms are grouped by the function they do in the finished car.",
        )
        .unwrap();
        let by_size = make("By size", &glossary.id, "Terms are grouped by size.").unwrap();
        assert_eq!(by_function.system_type, TYPE_TAXONOMY);
        assert_eq!(by_function.glossary_id.as_deref(), Some(glossary.id.as_str()));
        assert_eq!(
            by_function.taxonomy_hierarchy_strategy.as_deref(),
            Some("Terms are grouped by the function they do in the finished car.")
        );
        assert_eq!(conexus.taxonomies_of(&glossary.id).unwrap().len(), 2);

        // Each taxonomy shows the terms of the glossary, with its own tree.
        let moved = below(&by_function.id, &engine.id, &car.id).unwrap();
        assert_eq!(moved.parent_id.as_deref(), Some(car.id.as_str()));
        assert_eq!(moved.system_id, glossary.id);
        below(&by_function.id, &piston.id, &engine.id).unwrap();
        below(&by_size.id, &car.id, &piston.id).unwrap();
        let parent_in = |list: &str, term: &str| conexus.get_term(list, term).unwrap().parent_id;
        assert_eq!(parent_in(&by_function.id, &piston.id), Some(engine.id.clone()));
        assert_eq!(parent_in(&by_size.id, &piston.id), None);
        assert_eq!(parent_in(&by_size.id, &car.id), Some(piston.id.clone()));
        assert_eq!(parent_in(&glossary.id, &piston.id), None);
        assert_eq!(conexus.list_terms(&by_function.id).unwrap().len(), 3);

        // No circle, no term below itself, no parent from nowhere.
        assert!(below(&by_function.id, &car.id, &piston.id).is_err());
        assert!(below(&by_function.id, &car.id, &car.id).is_err());
        assert!(below(&by_function.id, &car.id, "no-such-term").is_err());

        // The definition stays in one place. A change made through a
        // taxonomy changes the term in the glossary.
        conexus
            .update_term(&by_size.id, &car.id, None, Some("A road vehicle."), None, None)
            .unwrap();
        assert_eq!(conexus.get_term(&glossary.id, &car.id).unwrap().definition, "A road vehicle.");

        // A term is deleted in the glossary, not in a taxonomy. Its children
        // in each tree move up to its parent there.
        assert!(conexus.delete_term(&by_function.id, &engine.id, None).is_err());
        conexus.delete_term(&glossary.id, &engine.id, None).unwrap();
        assert_eq!(parent_in(&by_function.id, &piston.id), Some(car.id.clone()));
        assert_eq!(conexus.list_terms(&by_size.id).unwrap().len(), 2);

        // Blank takes the parent off.
        below(&by_function.id, &piston.id, "").unwrap();
        assert_eq!(parent_in(&by_function.id, &piston.id), None);

        // The list of ready-made strategies starts with five. A person adds
        // to it. A name is used one time only.
        assert_eq!(conexus.list_strategy_choices().unwrap().len(), 5);
        conexus
            .add_strategy_choice("By location", "Terms are grouped by the place of each thing.")
            .unwrap();
        assert!(conexus.add_strategy_choice("By location", "A second rule.").is_err());
        assert!(conexus.add_strategy_choice("No rule", " ").is_err());
        let choices = conexus.list_strategy_choices().unwrap();
        assert_eq!(choices.len(), 6);
        assert_eq!(choices[5].name, "By location");

        // The strategy can change. It cannot be blank.
        assert!(conexus.set_hierarchy_strategy(&by_size.id, "", None).is_err());
        assert!(conexus.set_hierarchy_strategy(&glossary.id, "A rule.", None).is_err());
        let changed = conexus
            .set_hierarchy_strategy(&by_size.id, "Terms are grouped by weight.", None)
            .unwrap();
        assert_eq!(
            changed.taxonomy_hierarchy_strategy.as_deref(),
            Some("Terms are grouped by weight.")
        );

        // A glossary with taxonomies is not deleted. A taxonomy is.
        assert!(conexus.delete_system(&glossary.id).is_err());
        conexus.delete_system(&by_size.id).unwrap();
        conexus.delete_system(&by_function.id).unwrap();
        conexus.delete_system(&glossary.id).unwrap();
    }

    /// A database from before a taxonomy was its own object holds a taxonomy
    /// as a list with a parent on its terms. Opening it makes that list a
    /// glossary again, and moves the tree to a new taxonomy over it.
    #[test]
    fn an_old_taxonomy_becomes_a_glossary_and_a_taxonomy_when_a_database_opens() {
        use crate::models::TYPE_TAXONOMY;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sqlite");
        let (id, car, engine) = {
            let conexus = Conexus::open_path(&path).unwrap();
            conexus.seed_lookups().unwrap();
            let system = conexus
                .create_system("Car parts", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
                .unwrap();
            let car = conexus
                .create_term(&system.id, "Car", "A road vehicle.", LIFECYCLE_DRAFT_ID, None)
                .unwrap();
            let engine = conexus
                .create_term(&system.id, "Engine", "Makes the power.", LIFECYCLE_DRAFT_ID, None)
                .unwrap();
            // Put the database back to how it was before the change.
            conexus
                .conn
                .execute_batch(&format!(
                    r#"
UPDATE knowledge_based_system SET type = 'taxonomy';
UPDATE term SET parent_id = '{}' WHERE id = '{}';
DROP TABLE taxonomy_parent;
DROP TABLE strategy_choice;
ALTER TABLE knowledge_based_system DROP COLUMN glossary_id;
ALTER TABLE knowledge_based_system DROP COLUMN taxonomy_hierarchy_strategy;
DROP TABLE IF EXISTS dictionary_entry;
DROP TABLE IF EXISTS glossary_connector;
DROP TABLE IF EXISTS author;
ALTER TABLE knowledge_based_system DROP COLUMN origin;
ALTER TABLE knowledge_based_system DROP COLUMN author_id;
ALTER TABLE knowledge_based_system DROP COLUMN source_url;
ALTER TABLE knowledge_based_system DROP COLUMN source_publisher;
ALTER TABLE knowledge_based_system DROP COLUMN source_reference;
DELETE FROM schema_migrations WHERE version >= 11;
"#,
                    car.id, engine.id
                ))
                .unwrap();
            (system.id, car.id, engine.id)
        };
        let conexus = Conexus::open_path(&path).unwrap();
        assert_eq!(conexus.schema_version().unwrap(), 13);
        assert_eq!(conexus.get_system(&id).unwrap().system_type, TYPE_GLOSSARY);
        assert_eq!(conexus.get_term(&id, &engine).unwrap().parent_id, None);
        let taxonomies = conexus.taxonomies_of(&id).unwrap();
        assert_eq!(taxonomies.len(), 1);
        assert_eq!(taxonomies[0].system_type, TYPE_TAXONOMY);
        assert_eq!(taxonomies[0].knowledge_based_system_name, "Car parts taxonomy");
        assert_eq!(
            conexus.get_term(&taxonomies[0].id, &engine).unwrap().parent_id,
            Some(car)
        );
    }

    /// A SKOS list has its tree in the list itself. The SKOS file names the
    /// parent as the broader concept. A taxonomy is not promoted: its
    /// glossary is.
    #[test]
    fn a_skos_list_keeps_its_tree() {
        use crate::models::{NewTerm, PromotionRequest, TYPE_SKOS};
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Car parts", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let car = conexus
            .create_term(&system.id, "Car", "A road vehicle.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let request = PromotionRequest {
            namespace: "https://example.com/vocab/car/".into(),
            prefix: "car".into(),
            ..PromotionRequest::default()
        };
        let taxonomy = conexus
            .create_taxonomy("By use", "", &system.id, "Terms are grouped by use.", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        assert!(conexus.promote_to_skos(&taxonomy.id, &request, None).is_err());

        let promoted = conexus.promote_to_skos(&system.id, &request, None).unwrap();
        assert_eq!(promoted.system_type, TYPE_SKOS);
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

    #[test]
    fn authors_and_glossary_origin_round_trip() {
        let (conexus, _dir) = open_temp();
        let author = conexus
            .create_author(
                "ISO",
                AUTHOR_STANDARDS_BODY,
                Some("https://www.iso.org/"),
                "Standards body",
                Some("tester"),
            )
            .unwrap();
        assert_eq!(author.author_type, AUTHOR_STANDARDS_BODY);
        let system = conexus
            .create_system("External words", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        assert_eq!(system.origin, ORIGIN_INTERNAL);
        let updated = conexus
            .update_system_details(
                &system.id,
                None,
                None,
                None,
                None,
                None,
                Some(ORIGIN_EXTERNAL),
                Some(&author.id),
                Some("https://example.com/words"),
                Some("Example Press"),
                Some("Example glossary, 2026"),
                Some("tester"),
            )
            .unwrap();
        assert_eq!(updated.origin, ORIGIN_EXTERNAL);
        assert_eq!(updated.author_id.as_deref(), Some(author.id.as_str()));
        assert_eq!(updated.source_publisher.as_deref(), Some("Example Press"));
        assert_eq!(
            conexus.list_glossary_connectors(&system.id).unwrap(),
            vec![CONNECTOR_PERSONAL.to_string()]
        );
    }

    #[test]
    fn personal_dictionary_import_stores_provenance() {
        let (conexus, _dir) = open_temp();
        let system = conexus
            .create_system("Parts", "", TYPE_GLOSSARY, "en", LIFECYCLE_DRAFT_ID, None)
            .unwrap();
        let (term, stored) = conexus
            .add_personal_definition(
                &system.id,
                "Tire",
                "The rubber covering on a wheel.",
                Some("noun"),
                1,
                Some("tester"),
            )
            .unwrap();
        assert_eq!(term.word, "Tire");
        assert_eq!(stored.connector_id, CONNECTOR_PERSONAL);
        assert_eq!(stored.term_id.as_deref(), Some(term.id.as_str()));
        assert_eq!(stored.entry.source.kind, SourceKind::Personal);
        let found = conexus
            .lookup_dictionary(Some(&system.id), CONNECTOR_PERSONAL, "tire", "en")
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].definition, "The rubber covering on a wheel.");
    }
}
