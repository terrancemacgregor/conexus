//! Pull the terms a document defines out of that document.
//!
//! Two passes, in this order:
//!
//! 1. **Text.** Plain reading of shapes that are already a definition: a table,
//!    a heading with a paragraph under it, a `Word: meaning` line. This costs
//!    nothing, it never invents anything, and it is right every time the
//!    document was laid out with any care.
//! 2. **Model.** What is left over goes to a language model, which reads the
//!    prose and says which words the document defines. This finds the ones that
//!    are buried in a sentence, and it can be wrong.
//!
//! Nothing here writes to a terms list. It returns candidates, marked with the
//! pass that found them, and a person decides. That split is the whole point:
//! the machine reads, the person agrees.

use serde::{Deserialize, Serialize};

use crate::error::{ConexusError, Result};
use crate::models::{LIMIT_DEFINITION, LIMIT_DOCUMENT, LIMIT_WORD};

/// Where the settings for this tool live in the `setting` table.
pub const SETTING_PROVIDER: &str = "extract.provider";
pub const SETTING_BASE_URL: &str = "extract.base_url";
pub const SETTING_MODEL: &str = "extract.model";
pub const SETTING_API_KEY: &str = "extract.api_key";

/// Which pass found a candidate.
pub const FOUND_BY_TEXT: &str = "text";
pub const FOUND_BY_MODEL: &str = "model";

/// How a service wants to be talked to. Two shapes cover every service worth
/// pointing this at today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    /// `POST /chat/completions`, key in `Authorization: Bearer`. xAI, OpenAI,
    /// Ollama, OpenRouter, LM Studio and most others all speak this.
    OpenAi,
    /// `POST /messages`, key in `x-api-key`, with a version header.
    Anthropic,
}

/// A service this tool knows how to call. The list is only here to fill the
/// form in with sensible values. A person may type any address and any model
/// name, so a service that is not on this list still works.
pub struct Provider {
    pub id: &'static str,
    pub label: &'static str,
    pub base_url: &'static str,
    /// Where to go and get a key.
    pub key_url: &'static str,
    pub wire: Wire,
}

pub const PROVIDERS: &[Provider] = &[
    Provider {
        id: "xai",
        label: "xAI (Grok)",
        base_url: "https://api.x.ai/v1",
        key_url: "https://console.x.ai",
        wire: Wire::OpenAi,
    },
    Provider {
        id: "anthropic",
        label: "Anthropic",
        base_url: "https://api.anthropic.com/v1",
        key_url: "https://console.anthropic.com/settings/keys",
        wire: Wire::Anthropic,
    },
    Provider {
        id: "openai",
        label: "OpenAI",
        base_url: "https://api.openai.com/v1",
        key_url: "https://platform.openai.com/api-keys",
        wire: Wire::OpenAi,
    },
    Provider {
        id: "custom",
        label: "Anything OpenAI compatible",
        base_url: "http://127.0.0.1:11434/v1",
        key_url: "",
        wire: Wire::OpenAi,
    },
];

pub const DEFAULT_PROVIDER: &str = "xai";

pub fn provider_by_id(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id == id)
}

/// How this machine is set up to call a model. The key is in here, so this
/// struct is never serialized out of the process.
#[derive(Debug, Clone)]
pub struct ProviderConfig {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

impl ProviderConfig {
    pub fn wire(&self) -> Wire {
        provider_by_id(&self.provider)
            .map(|p| p.wire)
            .unwrap_or(Wire::OpenAi)
    }

    /// True when there is enough here to make a call.
    pub fn is_ready(&self) -> bool {
        !self.base_url.trim().is_empty()
            && !self.model.trim().is_empty()
            && !self.api_key.trim().is_empty()
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.base_url.trim_end_matches('/'), path)
    }
}

/// What the editor is allowed to see about the setup. The key itself never
/// leaves the machine, so this carries only the tail of it, which is enough for
/// a person to tell one key from another.
#[derive(Debug, Serialize)]
pub struct ConfigView {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub configured: bool,
    pub key_hint: String,
}

/// Show a key as its last four characters. A key too short to be real is shown
/// as nothing rather than in full.
pub fn key_hint(key: &str) -> String {
    let key = key.trim();
    if key.chars().count() < 8 {
        return String::new();
    }
    let tail: String = key.chars().rev().take(4).collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("ends {tail}")
}

/// One word the document might define.
#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub word: String,
    pub definition: String,
    /// The line, heading, or sentence it came out of, so a reader can check it.
    pub source: String,
    /// `text` or `model`.
    pub found_by: String,
}

impl Candidate {
    fn new(word: &str, definition: &str, source: &str, found_by: &str) -> Option<Self> {
        let word = clean_word(word);
        let definition = clean_definition(definition);
        if !usable(&word, &definition) {
            return None;
        }
        Some(Candidate {
            word,
            definition,
            source: source.trim().chars().take(300).collect(),
            found_by: found_by.to_string(),
        })
    }
}

/// A word and a meaning worth showing somebody. Anything blank, anything longer
/// than the field will hold, and anything too short to be a definition is
/// dropped here rather than failing later at the save.
fn usable(word: &str, definition: &str) -> bool {
    !word.is_empty()
        && !definition.is_empty()
        && word.chars().count() <= LIMIT_WORD
        && definition.chars().count() <= LIMIT_DEFINITION
        // A word of eight or more words is a sentence, not a term.
        && word.split_whitespace().count() <= 8
        && definition.chars().count() >= 10
}

/// Take the markdown and the punctuation off a word.
fn clean_word(word: &str) -> String {
    let word = word.trim().trim_matches(|c| c == '*' || c == '_' || c == '`');
    word.trim()
        .trim_end_matches([':', '-', '.', ','])
        .trim()
        .to_string()
}

fn clean_definition(definition: &str) -> String {
    let mut out = String::new();
    for line in definition.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(line);
    }
    out.trim()
        .trim_start_matches([':', '-', '='])
        .trim()
        .to_string()
}

/// Both passes, merged. The text pass wins any word both passes found, because
/// it copied the document and the model rewrote it.
pub fn merge(text_pass: Vec<Candidate>, model_pass: Vec<Candidate>) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    for candidate in text_pass.into_iter().chain(model_pass) {
        let key = candidate.word.to_lowercase();
        if out.iter().any(|c| c.word.to_lowercase() == key) {
            continue;
        }
        out.push(candidate);
    }
    out.sort_by_key(|candidate| candidate.word.to_lowercase());
    out
}

/* ---------- pass one: reading the layout ---------- */

/// Words a header cell uses for the term column. A table row that starts with
/// one of these is the header, not a term.
const HEADER_WORDS: &[&str] = &["term", "word", "name", "item", "entry", "abbreviation", "acronym"];

/// Find every definition the document already spells out as one.
pub fn from_text(text: &str) -> Vec<Candidate> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<Candidate> = Vec::new();
    let mut index = 0usize;

    while index < lines.len() {
        let raw = lines[index];
        let line = raw.trim();
        index += 1;
        if line.is_empty() {
            continue;
        }

        // A markdown table: | Term | Meaning |
        if line.starts_with('|') && line.matches('|').count() >= 3 {
            let cells: Vec<&str> = line
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            if cells.len() >= 2 {
                let first = cells[0].trim_matches(|c| c == '*' || c == '-' || c == ' ');
                let is_rule = cells.iter().all(|c| {
                    !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ')
                });
                let is_header = HEADER_WORDS.contains(&first.to_lowercase().as_str());
                if !is_rule && !is_header {
                    if let Some(found) = Candidate::new(cells[0], cells[1], line, FOUND_BY_TEXT) {
                        out.push(found);
                    }
                }
            }
            continue;
        }

        // A heading, then the paragraph under it.
        if let Some(rest) = line.strip_prefix('#') {
            let heading = rest.trim_start_matches('#').trim();
            let mut body = String::new();
            while index < lines.len() {
                let next = lines[index].trim();
                if next.is_empty() || next.starts_with('#') || next.starts_with('|') {
                    break;
                }
                if !body.is_empty() {
                    body.push(' ');
                }
                body.push_str(next);
                index += 1;
            }
            if let Some(found) = Candidate::new(heading, &body, line, FOUND_BY_TEXT) {
                out.push(found);
            }
            continue;
        }

        // A definition list: the term on one line, the meaning under it after a colon.
        if index < lines.len() {
            let next = lines[index].trim();
            if let Some(body) = next.strip_prefix(": ") {
                if let Some(found) = Candidate::new(line, body, line, FOUND_BY_TEXT) {
                    out.push(found);
                    index += 1;
                    continue;
                }
            }
        }

        // A word and its meaning on one line, split by a colon or a dash.
        let body = line.trim_start_matches(['-', '*', '+', ' ']);
        if let Some(found) = split_line(body) {
            out.push(found);
        }
    }

    out
}

/// `Word: meaning`, or `Word - meaning`. The word half has to look like a term:
/// short, and not a sentence. The meaning half has to be long enough to be a
/// definition rather than a value in a list of settings.
fn split_line(line: &str) -> Option<Candidate> {
    for (mark, least) in [(": ", 10usize), (" - ", 20), (" -- ", 20), (" = ", 20)] {
        let Some(at) = line.find(mark) else { continue };
        let (word, definition) = line.split_at(at);
        let definition = &definition[mark.len()..];
        // A colon inside a sentence, not after a term.
        if word.trim().chars().count() > 60 || word.split_whitespace().count() > 6 {
            continue;
        }
        if definition.trim().chars().count() < least {
            continue;
        }
        // A web address, a time, a file path: not a definition.
        if word.trim().ends_with("http") || word.trim().ends_with("https") {
            continue;
        }
        return Candidate::new(word, definition, line, FOUND_BY_TEXT);
    }
    None
}

/* ---------- pass two: asking a model ---------- */

/// How much of the document goes into one call. Small enough that a model reads
/// all of it with care, large enough that a normal page is one call.
const CHUNK: usize = 16_000;

const SYSTEM_PROMPT: &str = "\
You read a document and report the words that the document itself defines.

Rules you do not break:
- Report a word only when the document states what it means. If you had to work \
the meaning out yourself, leave it out.
- Copy the meaning from the document. Say it in plain words, at a grade 10 \
reading level, as one sentence that stands on its own.
- Do not start the definition by repeating the word. Write the meaning only, the \
way a glossary does.
- Leave out ordinary English words the document uses but does not define.
- Leave out anything shown only by an example, with no statement of meaning.
- One entry per word. Never repeat a word.
- Quote the sentence you took it from, word for word, in the source field.
- Never use an em dash, an en dash, a curly quote, or an ellipsis character.

Answer with JSON only, in this shape, and nothing else:
{\"terms\":[{\"word\":\"...\",\"definition\":\"...\",\"source\":\"...\"}]}

An empty list is a correct answer when the document defines nothing.";

#[derive(Deserialize)]
struct ModelTerms {
    #[serde(default)]
    terms: Vec<ModelTerm>,
}

#[derive(Deserialize)]
struct ModelTerm {
    #[serde(default)]
    word: String,
    #[serde(default)]
    definition: String,
    #[serde(default)]
    source: String,
}

/// Break a document into pieces a model can read in one go, cutting at blank
/// lines so a definition is never split down the middle.
pub fn chunks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for block in text.split("\n\n") {
        if !current.is_empty() && current.len() + block.len() + 2 > CHUNK {
            out.push(std::mem::take(&mut current));
        }
        if block.len() > CHUNK {
            // One block bigger than a whole call. Cut it on character count.
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            let mut rest = block;
            while rest.len() > CHUNK {
                let cut = floor_char_boundary(rest, CHUNK);
                out.push(rest[..cut].to_string());
                rest = &rest[cut..];
            }
            current.push_str(rest);
            continue;
        }
        if !current.is_empty() {
            current.push_str("\n\n");
        }
        current.push_str(block);
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

/// The largest index at or below `at` that does not cut a character in half.
fn floor_char_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// Send the whole document to the model, a chunk at a time, and collect what it
/// says. One chunk that fails does not lose the others: the error comes back
/// only when every chunk failed.
pub async fn from_model(config: &ProviderConfig, text: &str) -> Result<Vec<Candidate>> {
    if !config.is_ready() {
        return Err(ConexusError::NoProvider);
    }
    let pieces = chunks(text);
    let mut out: Vec<Candidate> = Vec::new();
    let mut last_error: Option<ConexusError> = None;
    let mut worked = false;

    for piece in pieces {
        match ask_once(config, &piece).await {
            Ok(found) => {
                worked = true;
                for candidate in found {
                    let key = candidate.word.to_lowercase();
                    if !out.iter().any(|c| c.word.to_lowercase() == key) {
                        out.push(candidate);
                    }
                }
            }
            Err(error) => last_error = Some(error),
        }
    }

    if !worked {
        if let Some(error) = last_error {
            return Err(error);
        }
    }
    Ok(out)
}

async fn ask_once(config: &ProviderConfig, piece: &str) -> Result<Vec<Candidate>> {
    let user = format!(
        "Report the words this document defines.\n\n--- document ---\n{piece}\n--- end ---"
    );
    let answer = call_model(config, SYSTEM_PROMPT, &user, 240).await?;
    let json = json_body(&answer).ok_or_else(|| {
        ConexusError::Provider("the model did not answer with JSON".to_string())
    })?;
    let parsed: ModelTerms = serde_json::from_str(&json)
        .map_err(|error| ConexusError::Provider(format!("the model sent bad JSON: {error}")))?;
    Ok(parsed
        .terms
        .into_iter()
        .filter_map(|term| {
            Candidate::new(&term.word, &term.definition, &term.source, FOUND_BY_MODEL)
        })
        .collect())
}

/// Take the JSON object out of an answer that may be wrapped in a code fence or
/// padded with a sentence on either side.
fn json_body(answer: &str) -> Option<String> {
    let start = answer.find('{')?;
    let end = answer.rfind('}')?;
    if end <= start {
        return None;
    }
    Some(answer[start..=end].to_string())
}

/* ---------- talking to the service ---------- */

fn client(seconds: u64) -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(seconds))
        .build()
        .map_err(|error| ConexusError::Provider(error.to_string()))
}

/// One question, one answer, in whichever shape the service speaks.
async fn call_model(
    config: &ProviderConfig,
    system: &str,
    user: &str,
    seconds: u64,
) -> Result<String> {
    let client = client(seconds)?;
    let request = match config.wire() {
        Wire::OpenAi => client
            .post(config.url("chat/completions"))
            .bearer_auth(&config.api_key)
            .json(&serde_json::json!({
                "model": config.model,
                "messages": [
                    { "role": "system", "content": system },
                    { "role": "user", "content": user },
                ],
                "temperature": 0,
            })),
        Wire::Anthropic => client
            .post(config.url("messages"))
            .header("x-api-key", &config.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&serde_json::json!({
                "model": config.model,
                "max_tokens": 8000,
                "system": system,
                "messages": [{ "role": "user", "content": user }],
            })),
    };

    let response = request
        .send()
        .await
        .map_err(|error| ConexusError::Provider(reason(error)))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|error| ConexusError::Provider(reason(error)))?;
    if !status.is_success() {
        return Err(ConexusError::Provider(service_error(status.as_u16(), &text)));
    }
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|_| ConexusError::Provider("the service did not answer with JSON".to_string()))?;

    let answer = match config.wire() {
        Wire::OpenAi => value
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        Wire::Anthropic => value
            .pointer("/content")
            .and_then(|v| v.as_array())
            .map(|blocks| {
                blocks
                    .iter()
                    .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                    .collect::<Vec<_>>()
                    .join("")
            }),
    };
    answer.filter(|a| !a.trim().is_empty()).ok_or_else(|| {
        ConexusError::Provider("the service answered with nothing".to_string())
    })
}

/// Say what went wrong in words somebody can act on.
fn reason(error: reqwest::Error) -> String {
    if error.is_timeout() {
        return "the service took too long to answer".to_string();
    }
    if error.is_connect() {
        return "could not reach the service at that address".to_string();
    }
    error.to_string()
}

/// Turn a service error body into one readable line.
fn service_error(status: u16, body: &str) -> String {
    let detail = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            for path in ["/error/message", "/error", "/message", "/detail"] {
                if let Some(text) = value.pointer(path).and_then(|v| v.as_str()) {
                    return Some(text.to_string());
                }
            }
            None
        })
        .unwrap_or_else(|| body.chars().take(200).collect());
    let hint = match status {
        401 | 403 => " Check the key.",
        404 => " Check the address and the model name.",
        429 => " The service is rate limiting. Wait and try again.",
        _ => "",
    };
    format!("{status}: {}.{hint}", detail.trim().trim_end_matches('.'))
}

/// Ask the service which models this key can use, so nobody has to guess a
/// model name. Returns the ids, sorted.
pub async fn list_models(config: &ProviderConfig) -> Result<Vec<String>> {
    if config.api_key.trim().is_empty() || config.base_url.trim().is_empty() {
        return Err(ConexusError::NoProvider);
    }
    let client = client(20)?;
    let url = config.url("models");
    let request = match config.wire() {
        Wire::OpenAi => client.get(&url).bearer_auth(&config.api_key),
        Wire::Anthropic => client
            .get(&url)
            .header("x-api-key", &config.api_key)
            .header("anthropic-version", "2023-06-01"),
    };
    let response = request
        .send()
        .await
        .map_err(|error| ConexusError::Provider(reason(error)))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|error| ConexusError::Provider(reason(error)))?;
    if !status.is_success() {
        return Err(ConexusError::Provider(service_error(status.as_u16(), &text)));
    }
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|_| ConexusError::Provider("the service did not answer with JSON".to_string()))?;
    let mut ids: Vec<String> = value
        .get("data")
        .and_then(|v| v.as_array())
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.get("id").and_then(|id| id.as_str()))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    Ok(ids)
}

/// A one word question, only to prove the key and the model work together.
pub async fn check(config: &ProviderConfig) -> Result<String> {
    if !config.is_ready() {
        return Err(ConexusError::NoProvider);
    }
    call_model(
        config,
        "Answer with one word.",
        "Say the word ready.",
        30,
    )
    .await
    .map(|answer| answer.trim().chars().take(80).collect())
}

/// Refuse a document too big to read before any of it is sent anywhere.
pub fn check_size(text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(ConexusError::Blank("document"));
    }
    if text.chars().count() > LIMIT_DOCUMENT {
        return Err(ConexusError::TooLong("document", LIMIT_DOCUMENT));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_table() {
        let found = from_text(
            "| Term | Meaning |\n|---|---|\n| Tire | The rubber covering on a wheel. |\n",
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].word, "Tire");
        assert_eq!(found[0].definition, "The rubber covering on a wheel.");
        assert_eq!(found[0].found_by, FOUND_BY_TEXT);
    }

    #[test]
    fn reads_a_heading_and_a_colon_line() {
        let found = from_text(
            "## Engine\nThe machine that makes a car move.\n\nCar: A road vehicle that carries people.\n",
        );
        let words: Vec<&str> = found.iter().map(|c| c.word.as_str()).collect();
        assert!(words.contains(&"Engine"));
        assert!(words.contains(&"Car"));
    }

    #[test]
    fn skips_a_sentence_with_a_colon_in_it() {
        let found = from_text(
            "There is one rule you must follow at all times on the shop floor: wear boots.\n",
        );
        assert!(found.is_empty());
    }

    #[test]
    fn the_text_pass_wins_a_word_both_passes_found() {
        let text = from_text("Tire: The rubber covering on a wheel that meets the road.\n");
        let model = vec![Candidate {
            word: "tire".into(),
            definition: "Something round on a car.".into(),
            source: String::new(),
            found_by: FOUND_BY_MODEL.into(),
        }];
        let merged = merge(text, model);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].found_by, FOUND_BY_TEXT);
    }

    #[test]
    fn a_key_is_never_shown_in_full() {
        assert_eq!(key_hint("xai-abcdefgh1234"), "ends 1234");
        assert_eq!(key_hint("short"), "");
    }

    #[test]
    fn json_comes_out_of_a_fenced_answer() {
        let body = json_body("Here you go:\n```json\n{\"terms\":[]}\n```\n").unwrap();
        assert_eq!(body, "{\"terms\":[]}");
    }

    #[test]
    fn chunks_cut_on_blank_lines() {
        let text = "a\n\n".repeat(20_000);
        let pieces = chunks(&text);
        assert!(pieces.len() > 1);
        assert!(pieces.iter().all(|p| p.len() <= CHUNK + 8));
    }
}
