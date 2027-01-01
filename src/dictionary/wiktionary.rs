//! Wiktionary dictionary connector.
//!
//! Looks up a word through the Wiktionary REST definition API and maps each
//! sense into the shared [`DictionaryEntry`] format. Gloss text is stored as a
//! payload so an import keeps working if the upstream page moves. Attribution
//! is CC BY-SA 4.0.
//!
//! Unit tests parse a checked-in fixture and never call the network. A live
//! lookup uses the same parser after a HTTP GET.

use chrono::Utc;
use serde::Deserialize;

use crate::dictionary::connector::DictionaryConnector;
use crate::dictionary::format::{
    DictionaryEntry, Sense, SourceKind, SourceReference, SourceStorage, CONNECTOR_WIKTIONARY,
};
use crate::error::{ConexusError, Result};
use crate::models::LIMIT_DEFINITION;

/// Default REST definition endpoint. The word is appended and URL-encoded.
pub const WIKTIONARY_DEFINITION_URL: &str =
    "https://en.wiktionary.org/api/rest_v1/page/definition";

/// Built-in Wiktionary adapter. By default it calls the live REST API. Tests
/// inject JSON through [`WiktionaryConnector::with_fixture`] so `cargo test`
/// never needs the network.
pub struct WiktionaryConnector {
    /// When set, `lookup` returns this JSON instead of calling the network.
    fixture_json: Option<String>,
    /// Optional override of the base definition URL (no trailing slash).
    base_url: String,
}

impl Default for WiktionaryConnector {
    fn default() -> Self {
        Self::new()
    }
}

impl WiktionaryConnector {
    pub fn new() -> Self {
        Self {
            fixture_json: None,
            base_url: WIKTIONARY_DEFINITION_URL.to_string(),
        }
    }

    /// Build a connector that answers every lookup from fixed JSON. Used by
    /// unit tests so parsing stays deterministic offline.
    pub fn with_fixture(json: impl Into<String>) -> Self {
        Self {
            fixture_json: Some(json.into()),
            base_url: WIKTIONARY_DEFINITION_URL.to_string(),
        }
    }

    /// Map one Wiktionary REST definition document into shared entries. The
    /// `language` is a short code such as `en`. Unknown languages yield an
    /// empty list, not an error.
    pub fn entries_from_json(
        word: &str,
        language: &str,
        json: &str,
    ) -> Result<Vec<DictionaryEntry>> {
        let word = word.trim();
        if word.is_empty() {
            return Err(ConexusError::Blank("word"));
        }
        let language = normalize_language(language);
        let root: serde_json::Map<String, serde_json::Value> = serde_json::from_str(json)
            .map_err(|err| {
                ConexusError::Invalid(
                    "wiktionary response",
                    format!("JSON is not an object: {err}"),
                )
            })?;
        let Some(section) = root.get(&language) else {
            return Ok(Vec::new());
        };
        let groups: Vec<WiktionaryPosGroup> = serde_json::from_value(section.clone()).map_err(
            |err| {
                ConexusError::Invalid(
                    "wiktionary response",
                    format!("language section is not a list of senses: {err}"),
                )
            },
        )?;

        let accessed_at = Utc::now().format("%Y-%m-%d").to_string();
        let page_url = format!(
            "https://en.wiktionary.org/wiki/{}",
            urlencoding_path_segment(word)
        );
        let mut entries = Vec::new();
        let mut ordinal: u32 = 0;
        for group in groups {
            let pos = clean_part_of_speech(&group.part_of_speech);
            for item in group.definitions {
                let definition = strip_html(&item.definition);
                if definition.is_empty() {
                    continue;
                }
                let definition = if definition.chars().count() > LIMIT_DEFINITION {
                    definition.chars().take(LIMIT_DEFINITION).collect()
                } else {
                    definition
                };
                ordinal += 1;
                let sense_id = match &pos {
                    Some(name) => format!("wiktionary:{name}:{ordinal}"),
                    None => format!("wiktionary:{ordinal}"),
                };
                entries.push(DictionaryEntry::new(
                    word,
                    Sense {
                        id: sense_id,
                        part_of_speech: pos.clone(),
                        ordinal,
                    },
                    definition.clone(),
                    SourceReference {
                        kind: SourceKind::Url,
                        identifier: page_url.clone(),
                        title: format!("{word} - Wiktionary"),
                        accessed_at: Some(accessed_at.clone()),
                        author: Some("Wiktionary contributors".into()),
                        publisher: Some("Wiktionary".into()),
                        storage: SourceStorage::Payload(definition),
                    },
                ));
            }
        }
        Ok(entries)
    }

    fn fetch_json(&self, word: &str) -> Result<String> {
        if let Some(json) = &self.fixture_json {
            return Ok(json.clone());
        }
        let encoded = urlencoding_path_segment(word.trim());
        let url = format!("{}/{encoded}", self.base_url.trim_end_matches('/'));
        // The connector trait is sync (CLI and store call it directly). Drive
        // the existing async HTTP client from here. When an async runtime is
        // already running (HTTP handlers), borrow it; otherwise start one.
        let fetch = async {
            let client = reqwest::Client::builder()
                .user_agent(concat!(
                    "Conexus/",
                    env!("CARGO_PKG_VERSION"),
                    " (dictionary connector; +https://github.com/terrancemacgregor/conexus)"
                ))
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .map_err(|err| ConexusError::DictionarySource(err.to_string()))?;
            let response = client
                .get(&url)
                .send()
                .await
                .map_err(|err| ConexusError::DictionarySource(err.to_string()))?;
            let status = response.status();
            if status.as_u16() == 404 {
                return Ok("{}".into());
            }
            if !status.is_success() {
                return Err(ConexusError::DictionarySource(format!(
                    "Wiktionary answered HTTP {status}"
                )));
            }
            response
                .text()
                .await
                .map_err(|err| ConexusError::DictionarySource(err.to_string()))
        };
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            tokio::task::block_in_place(|| handle.block_on(fetch))
        } else {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|err| ConexusError::DictionarySource(err.to_string()))?;
            runtime.block_on(fetch)
        }
    }
}

impl DictionaryConnector for WiktionaryConnector {
    fn id(&self) -> &'static str {
        CONNECTOR_WIKTIONARY
    }

    fn label(&self) -> &'static str {
        "Wiktionary"
    }

    fn license(&self) -> &'static str {
        "CC BY-SA 4.0"
    }

    fn lookup(&self, word: &str, language: &str) -> Result<Vec<DictionaryEntry>> {
        let json = self.fetch_json(word)?;
        Self::entries_from_json(word, language, &json)
    }
}

#[derive(Debug, Deserialize)]
struct WiktionaryPosGroup {
    #[serde(default, rename = "partOfSpeech")]
    part_of_speech: String,
    #[serde(default)]
    definitions: Vec<WiktionarySense>,
}

#[derive(Debug, Deserialize)]
struct WiktionarySense {
    #[serde(default)]
    definition: String,
}

fn normalize_language(language: &str) -> String {
    let trimmed = language.trim().to_lowercase();
    if trimmed.is_empty() {
        "en".into()
    } else {
        trimmed
    }
}

fn clean_part_of_speech(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_lowercase())
}

/// Turn a path segment into a form safe for a URL path. Spaces become
/// underscores the way Wiktionary titles do, then the rest is percent-encoded.
fn urlencoding_path_segment(word: &str) -> String {
    let title = word.trim().replace(' ', "_");
    let mut out = String::with_capacity(title.len());
    for ch in title.chars() {
        match ch {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => out.push(ch),
            _ => {
                for byte in ch.to_string().as_bytes() {
                    out.push('%');
                    out.push_str(&format!("{byte:02X}"));
                }
            }
        }
    }
    out
}

/// Drop HTML tags and decode the few entities the REST API uses in glosses.
fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            for next in chars.by_ref() {
                if next == '>' {
                    break;
                }
            }
            continue;
        }
        if ch == '&' {
            let mut entity = String::new();
            while let Some(next) = chars.peek().copied() {
                chars.next();
                if next == ';' {
                    break;
                }
                entity.push(next);
                if entity.len() > 10 {
                    break;
                }
            }
            out.push_str(match entity.as_str() {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" | "#39" | "#x27" => "'",
                "nbsp" => " ",
                other if other.starts_with('#') => {
                    if let Some(value) = decode_numeric_entity(other) {
                        out.push(value);
                        continue;
                    }
                    "&"
                }
                _ => {
                    out.push('&');
                    out.push_str(&entity);
                    continue;
                }
            });
            continue;
        }
        if ch.is_whitespace() {
            if out.ends_with(' ') || out.is_empty() {
                continue;
            }
            out.push(' ');
            continue;
        }
        out.push(ch);
    }
    out.trim().to_string()
}

fn decode_numeric_entity(entity: &str) -> Option<char> {
    let body = entity.strip_prefix('#')?;
    let value = if let Some(hex) = body.strip_prefix('x').or_else(|| body.strip_prefix('X')) {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        body.parse().ok()?
    };
    char::from_u32(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("fixtures/tire_en.json");

    #[test]
    fn fixture_maps_english_senses_with_url_payload_and_attribution() {
        let connector = WiktionaryConnector::with_fixture(FIXTURE);
        let entries = connector.lookup("tire", "en").unwrap();
        assert!(!entries.is_empty());
        assert!(entries.len() >= 3);

        let first = &entries[0];
        assert_eq!(first.word, "tire");
        assert_eq!(first.sense.ordinal, 1);
        assert!(first.sense.id.starts_with("wiktionary:"));
        assert!(!first.definition.is_empty());
        assert!(!first.definition.contains('<'));
        assert_eq!(first.source.kind, SourceKind::Url);
        assert_eq!(
            first.source.identifier,
            "https://en.wiktionary.org/wiki/tire"
        );
        assert_eq!(first.source.title, "tire - Wiktionary");
        assert_eq!(first.source.publisher.as_deref(), Some("Wiktionary"));
        assert_eq!(
            first.source.author.as_deref(),
            Some("Wiktionary contributors")
        );
        assert!(first.source.accessed_at.is_some());
        assert!(matches!(
            &first.source.storage,
            SourceStorage::Payload(body) if body == &first.definition
        ));

        let nouns: Vec<_> = entries
            .iter()
            .filter(|e| e.sense.part_of_speech.as_deref() == Some("noun"))
            .collect();
        assert!(!nouns.is_empty());
        assert!(nouns.iter().any(|e| e.definition.to_lowercase().contains("rubber")));
    }

    #[test]
    fn missing_language_section_is_empty_not_an_error() {
        let entries =
            WiktionaryConnector::entries_from_json("tire", "fr", FIXTURE).unwrap();
        assert!(entries.is_empty());
    }

    #[test]
    fn blank_word_is_refused() {
        assert!(matches!(
            WiktionaryConnector::entries_from_json("  ", "en", "{}"),
            Err(ConexusError::Blank("word"))
        ));
    }

    #[test]
    fn strip_html_removes_tags_and_entities() {
        assert_eq!(
            strip_html("A <a href=\"/wiki/tool\">tool</a> &amp; a <b>device</b>."),
            "A tool & a device."
        );
        assert_eq!(strip_html("   "), "");
        assert_eq!(strip_html("plain text"), "plain text");
    }

    #[test]
    fn path_segment_encodes_spaces_like_wiktionary_titles() {
        assert_eq!(urlencoding_path_segment("tire"), "tire");
        assert_eq!(urlencoding_path_segment("ice cream"), "ice_cream");
    }

    #[test]
    fn open_connector_builds_live_wiktionary_adapter() {
        let connector = crate::dictionary::open_connector(CONNECTOR_WIKTIONARY).unwrap();
        assert_eq!(connector.id(), CONNECTOR_WIKTIONARY);
        assert_eq!(connector.license(), "CC BY-SA 4.0");
    }
}
