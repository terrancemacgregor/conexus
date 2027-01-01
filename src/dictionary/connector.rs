//! The adapter trait every dictionary source implements.
//!
//! Core code talks to `DictionaryConnector`. The personal connector is the
//! first implementation. Wiktionary and other external datasets plug in later
//! by implementing the same trait and mapping into the shared format.

use crate::dictionary::format::{DictionaryEntry, CONNECTOR_PERSONAL, CONNECTOR_WIKTIONARY};
use crate::dictionary::personal::PersonalConnector;
use crate::error::{ConexusError, Result};

/// Static facts about a connector, for menus and docs. The list is only here
/// so a host can show what sources exist; a connector still has to be built
/// and loaded before it can answer a lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectorInfo {
    pub id: &'static str,
    pub label: &'static str,
    /// Short license line a person can read (for example CC BY-SA 4.0).
    pub license: &'static str,
    /// True when glosses may be stored as payloads.
    pub archivable: bool,
    /// True when `open_connector` can build this source today.
    pub available: bool,
}

/// Every known connector, in the order a picker should show them. External
/// rows stay listed with `available: false` until their adapter lands.
pub const CONNECTORS: &[ConnectorInfo] = &[
    ConnectorInfo {
        id: CONNECTOR_PERSONAL,
        label: "Personal definitions",
        license: "Owned by the project",
        archivable: true,
        available: true,
    },
    ConnectorInfo {
        id: CONNECTOR_WIKTIONARY,
        label: "Wiktionary",
        license: "CC BY-SA 4.0",
        archivable: true,
        available: false,
    },
];

pub fn connector_by_id(id: &str) -> Option<&'static ConnectorInfo> {
    CONNECTORS.iter().find(|c| c.id == id)
}

/// One source of definitions. Each adapter maps its native schema into
/// [`DictionaryEntry`].
pub trait DictionaryConnector: Send + Sync {
    /// Stable id used when a glossary picks this source.
    fn id(&self) -> &'static str;

    fn label(&self) -> &'static str;

    fn license(&self) -> &'static str;

    /// Look up a word in one language (`en`, `fr`, …) and return every sense
    /// in the shared format. An empty list means the source has no entry.
    fn lookup(&self, word: &str, language: &str) -> Result<Vec<DictionaryEntry>>;
}

/// Build a built-in connector by id. Unknown ids, and ids that are only
/// reserved for a later adapter, are refused.
pub fn open_connector(id: &str) -> Result<Box<dyn DictionaryConnector>> {
    match id {
        CONNECTOR_PERSONAL => Ok(Box::new(PersonalConnector::new())),
        CONNECTOR_WIKTIONARY => Err(ConexusError::Invalid(
            "dictionary connector",
            "wiktionary is reserved for a later adapter; use `personal` for now".into(),
        )),
        other => Err(ConexusError::Invalid(
            "dictionary connector",
            format!("unknown connector `{other}`"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_is_available_and_wiktionary_is_reserved() {
        let personal = connector_by_id(CONNECTOR_PERSONAL).unwrap();
        assert!(personal.available);
        assert!(personal.archivable);

        let wiktionary = connector_by_id(CONNECTOR_WIKTIONARY).unwrap();
        assert!(!wiktionary.available);
        assert_eq!(wiktionary.license, "CC BY-SA 4.0");
    }

    #[test]
    fn open_personal_connector() {
        let connector = open_connector(CONNECTOR_PERSONAL).unwrap();
        assert_eq!(connector.id(), CONNECTOR_PERSONAL);
        assert_eq!(connector.label(), "Personal definitions");
        assert!(connector.lookup("missing", "en").unwrap().is_empty());
    }

    #[test]
    fn open_wiktionary_is_refused_until_adapter_exists() {
        match open_connector(CONNECTOR_WIKTIONARY) {
            Err(ConexusError::Invalid("dictionary connector", _)) => {}
            Ok(_) => panic!("expected reserved-connector error"),
            Err(_) => panic!("expected Invalid for reserved connector"),
        }
    }

    #[test]
    fn open_connector_rejects_unknown() {
        match open_connector("wordnet") {
            Err(ConexusError::Invalid("dictionary connector", _)) => {}
            Ok(_) => panic!("expected unknown-connector error"),
            Err(_) => panic!("expected Invalid for unknown connector"),
        }
    }
}
