//! Dictionary connectors: one shared format, one adapter per source.
//!
//! External datasets (Wiktionary first, then others later) and the native
//! personal connector all produce the same shape — word, sense, definition,
//! source reference — so a glossary can swap sources without touching core
//! storage code.
//!
//! See `docs/architecture/dictionary-connectors.md`.

pub mod connector;
pub mod format;
pub mod personal;
pub mod wiktionary;

pub use connector::{
    connector_by_id, open_connector, ConnectorInfo, DictionaryConnector, CONNECTORS,
};
pub use format::{
    DictionaryEntry, Sense, SourceKind, SourceReference, SourceStorage, CONNECTOR_PERSONAL,
    CONNECTOR_WIKTIONARY,
};
pub use personal::PersonalConnector;
pub use wiktionary::WiktionaryConnector;
