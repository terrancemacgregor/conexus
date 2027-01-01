//! The native personal connector: definitions the user wrote.
//!
//! This is the foundational adapter. It uses the same shared format external
//! sources will use later, so a custom entry and an imported entry can sit
//! side by side in one glossary. Nothing here talks to the network; the
//! entries live with the connector until a later layer persists them in the
//! store.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::dictionary::connector::DictionaryConnector;
use crate::dictionary::format::{
    DictionaryEntry, Sense, SourceKind, SourceReference, SourceStorage, CONNECTOR_PERSONAL,
};
use crate::error::{ConexusError, Result};
use crate::models::{LIMIT_DEFINITION, LIMIT_WORD};

/// In-memory personal definitions for one project. A later sprint can back
/// this with the same SQLite file the glossary uses; the shared format does
/// not change when that happens.
#[derive(Debug, Default)]
pub struct PersonalConnector {
    /// Keyed by lowercase word, then by sense ordinal.
    entries: Mutex<BTreeMap<String, Vec<DictionaryEntry>>>,
}

impl PersonalConnector {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add or replace the personal definition for one sense of a word.
    pub fn upsert(
        &self,
        word: &str,
        definition: &str,
        part_of_speech: Option<&str>,
        ordinal: u32,
        author: Option<&str>,
    ) -> Result<DictionaryEntry> {
        let word = word.trim();
        let definition = definition.trim();
        if word.is_empty() {
            return Err(ConexusError::Blank("word"));
        }
        if definition.is_empty() {
            return Err(ConexusError::Blank("definition"));
        }
        if word.chars().count() > LIMIT_WORD {
            return Err(ConexusError::TooLong("word", LIMIT_WORD));
        }
        if definition.chars().count() > LIMIT_DEFINITION {
            return Err(ConexusError::TooLong("definition", LIMIT_DEFINITION));
        }
        let ordinal = if ordinal == 0 { 1 } else { ordinal };
        let sense_id = match part_of_speech {
            Some(pos) if !pos.is_empty() => format!("personal:{pos}:{ordinal}"),
            _ => format!("personal:{ordinal}"),
        };
        let entry = DictionaryEntry::new(
            word,
            Sense {
                id: sense_id,
                part_of_speech: part_of_speech
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
                ordinal,
            },
            definition,
            SourceReference {
                kind: SourceKind::Personal,
                identifier: format!("personal:{word}:{ordinal}"),
                title: "Personal definition".into(),
                accessed_at: None,
                author: author
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
                publisher: None,
                storage: SourceStorage::Payload(definition.to_string()),
            },
        );

        let key = word.to_lowercase();
        let mut guard = self.entries.lock().expect("personal connector lock");
        let list = guard.entry(key).or_default();
        if let Some(existing) = list.iter_mut().find(|e| e.sense.ordinal == ordinal) {
            *existing = entry.clone();
        } else {
            list.push(entry.clone());
            list.sort_by_key(|e| e.sense.ordinal);
        }
        Ok(entry)
    }

    /// Drop every personal sense for a word. Returns how many were removed.
    pub fn remove_word(&self, word: &str) -> usize {
        let mut guard = self.entries.lock().expect("personal connector lock");
        guard
            .remove(&word.trim().to_lowercase())
            .map(|v| v.len())
            .unwrap_or(0)
    }

    /// How many senses are held across every word.
    pub fn sense_count(&self) -> usize {
        let guard = self.entries.lock().expect("personal connector lock");
        guard.values().map(|v| v.len()).sum()
    }
}

impl DictionaryConnector for PersonalConnector {
    fn id(&self) -> &'static str {
        CONNECTOR_PERSONAL
    }

    fn label(&self) -> &'static str {
        "Personal definitions"
    }

    fn license(&self) -> &'static str {
        "Owned by the project"
    }

    fn lookup(&self, word: &str, _language: &str) -> Result<Vec<DictionaryEntry>> {
        let guard = self.entries.lock().expect("personal connector lock");
        Ok(guard
            .get(&word.trim().to_lowercase())
            .cloned()
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_and_lookup_round_trip() {
        let personal = PersonalConnector::new();
        personal
            .upsert(
                "Tire",
                "The rubber covering on a wheel.",
                Some("noun"),
                1,
                Some("Terry"),
            )
            .unwrap();

        let found = personal.lookup("tire", "en").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].word, "Tire");
        assert_eq!(found[0].definition, "The rubber covering on a wheel.");
        assert_eq!(found[0].sense.id, "personal:noun:1");
        assert_eq!(found[0].sense.part_of_speech.as_deref(), Some("noun"));
        assert_eq!(found[0].source.kind, SourceKind::Personal);
        assert_eq!(found[0].source.author.as_deref(), Some("Terry"));
        assert!(matches!(
            &found[0].source.storage,
            SourceStorage::Payload(body) if body == "The rubber covering on a wheel."
        ));
    }

    #[test]
    fn two_senses_coexist_under_one_word() {
        let personal = PersonalConnector::new();
        personal
            .upsert("bank", "The land beside a river.", Some("noun"), 1, None)
            .unwrap();
        personal
            .upsert("bank", "A place that keeps money.", Some("noun"), 2, None)
            .unwrap();
        let found = personal.lookup("Bank", "en").unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].sense.ordinal, 1);
        assert_eq!(found[1].sense.ordinal, 2);
        assert_eq!(personal.sense_count(), 2);
    }

    #[test]
    fn upsert_replaces_same_ordinal() {
        let personal = PersonalConnector::new();
        personal
            .upsert("car", "Old meaning.", None, 1, None)
            .unwrap();
        personal
            .upsert(
                "car",
                "A wheeled vehicle that moves independently.",
                None,
                1,
                Some("Terry"),
            )
            .unwrap();
        let found = personal.lookup("car", "en").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].definition,
            "A wheeled vehicle that moves independently."
        );
        assert_eq!(found[0].source.author.as_deref(), Some("Terry"));
    }

    #[test]
    fn blank_fields_are_refused() {
        let personal = PersonalConnector::new();
        assert!(matches!(
            personal.upsert("  ", "A meaning.", None, 1, None),
            Err(ConexusError::Blank("word"))
        ));
        assert!(matches!(
            personal.upsert("car", "   ", None, 1, None),
            Err(ConexusError::Blank("definition"))
        ));
    }

    #[test]
    fn too_long_fields_are_refused() {
        let personal = PersonalConnector::new();
        let long_word = "x".repeat(LIMIT_WORD + 1);
        let long_definition = "y".repeat(LIMIT_DEFINITION + 1);
        assert!(matches!(
            personal.upsert(&long_word, "ok", None, 1, None),
            Err(ConexusError::TooLong("word", LIMIT_WORD))
        ));
        assert!(matches!(
            personal.upsert("car", &long_definition, None, 1, None),
            Err(ConexusError::TooLong("definition", LIMIT_DEFINITION))
        ));
    }

    #[test]
    fn zero_ordinal_becomes_one() {
        let personal = PersonalConnector::new();
        let entry = personal
            .upsert(
                "engine",
                "Converts energy into motion.",
                Some("noun"),
                0,
                None,
            )
            .unwrap();
        assert_eq!(entry.sense.ordinal, 1);
        assert_eq!(entry.sense.id, "personal:noun:1");
    }

    #[test]
    fn remove_word_clears_senses() {
        let personal = PersonalConnector::new();
        personal
            .upsert("car", "A wheeled vehicle.", None, 1, None)
            .unwrap();
        personal
            .upsert("car", "A railroad carriage.", None, 2, None)
            .unwrap();
        assert_eq!(personal.remove_word("Car"), 2);
        assert!(personal.lookup("car", "en").unwrap().is_empty());
        assert_eq!(personal.sense_count(), 0);
    }

    #[test]
    fn trait_object_works_for_future_external_adapters() {
        let personal: Box<dyn DictionaryConnector> = Box::new(PersonalConnector::new());
        // External adapters will be opened the same way once they exist.
        assert_eq!(personal.id(), CONNECTOR_PERSONAL);
        assert!(personal.lookup("absent", "en").unwrap().is_empty());
    }
}
