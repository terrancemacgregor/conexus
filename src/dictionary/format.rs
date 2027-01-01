//! The shared format every dictionary connector writes into.
//!
//! One entry is one sense of one word, with the definition text and a source
//! reference that says where it came from. Swapping a personal definition for
//! a Wiktionary gloss later means loading a different adapter; this shape
//! stays the same.

use serde::{Deserialize, Serialize};

/// Built-in connector id for user-authored definitions.
pub const CONNECTOR_PERSONAL: &str = "personal";

/// Reserved id for the future Wiktionary adapter. Not implemented yet; listed
/// so hosts and docs can name the next plug-in without renaming later.
pub const CONNECTOR_WIKTIONARY: &str = "wiktionary";

/// What kind of work the citation points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Url,
    Book,
    Journal,
    Statute,
    /// A definition the user wrote. Only the personal connector uses this.
    Personal,
}

/// How the source is held beside the definition.
///
/// Archivable sources store a payload so the gloss survives if the upstream
/// page moves. Live-API sources that forbid caching stay as a pointer only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "mode", content = "body")]
pub enum SourceStorage {
    /// The text (or a compact snapshot) taken from the source.
    Payload(String),
    /// A live reference only. Nothing is copied.
    Pointer,
}

/// Where a definition came from. Oxford-style live references can be
/// pointers; archivable sources get a payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceReference {
    pub kind: SourceKind,
    /// A link or a citation string, depending on `kind`.
    pub identifier: String,
    pub title: String,
    /// When the source was read, as an ISO-8601 date (`YYYY-MM-DD`) or
    /// date-time. Optional for personal entries that never left the machine.
    #[serde(default)]
    pub accessed_at: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub publisher: Option<String>,
    pub storage: SourceStorage,
}

/// One sense of a word. Sense id stability across sources is an open
/// decision; for now the id is local to the connector that produced it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sense {
    /// Local to the source. Not promised stable across connectors.
    pub id: String,
    /// Part of speech when the source names one (`noun`, `verb`, …).
    #[serde(default)]
    pub part_of_speech: Option<String>,
    /// 1-based order of this sense under the word in the source.
    pub ordinal: u32,
}

/// The common shape every connector writes: word, sense, definition, source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryEntry {
    pub word: String,
    pub sense: Sense,
    pub definition: String,
    pub source: SourceReference,
}

impl DictionaryEntry {
    /// Build an entry with the fields every connector must fill.
    pub fn new(
        word: impl Into<String>,
        sense: Sense,
        definition: impl Into<String>,
        source: SourceReference,
    ) -> Self {
        Self {
            word: word.into(),
            sense,
            definition: definition.into(),
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_entry_round_trips_json() {
        let entry = DictionaryEntry::new(
            "tire",
            Sense {
                id: "personal:noun:1".into(),
                part_of_speech: Some("noun".into()),
                ordinal: 1,
            },
            "The rubber covering on a wheel.",
            SourceReference {
                kind: SourceKind::Personal,
                identifier: "personal:tire:1".into(),
                title: "Personal definition".into(),
                accessed_at: None,
                author: Some("Terry".into()),
                publisher: None,
                storage: SourceStorage::Payload("The rubber covering on a wheel.".into()),
            },
        );
        let json = serde_json::to_string(&entry).expect("serialize");
        let back: DictionaryEntry = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, entry);
        assert_eq!(back.source.kind, SourceKind::Personal);
        assert!(matches!(back.source.storage, SourceStorage::Payload(_)));
    }

    #[test]
    fn pointer_storage_serializes_without_body() {
        let source = SourceReference {
            kind: SourceKind::Url,
            identifier: "https://example.com/oxford/tire".into(),
            title: "tire".into(),
            accessed_at: Some("2027-01-01".into()),
            author: None,
            publisher: Some("Oxford".into()),
            storage: SourceStorage::Pointer,
        };
        let json = serde_json::to_string(&source).expect("serialize");
        assert!(json.contains("\"mode\":\"pointer\""));
        let back: SourceReference = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.storage, SourceStorage::Pointer);
    }

    #[test]
    fn source_kinds_cover_design_doc() {
        for kind in [
            SourceKind::Url,
            SourceKind::Book,
            SourceKind::Journal,
            SourceKind::Statute,
            SourceKind::Personal,
        ] {
            let json = serde_json::to_string(&kind).unwrap();
            let back: SourceKind = serde_json::from_str(&json).unwrap();
            assert_eq!(back, kind);
        }
    }

    #[test]
    fn reserved_wiktionary_id_is_stable_for_later_adapters() {
        assert_eq!(CONNECTOR_WIKTIONARY, "wiktionary");
        assert_ne!(CONNECTOR_PERSONAL, CONNECTOR_WIKTIONARY);
    }
}
