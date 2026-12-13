//! The SKOS list: the knowledge type after the glossary.
//!
//! A glossary is a word and a definition. That is enough for people. When
//! other software uses the words, it needs a fixed, unique name for each one.
//! A SKOS list adds that: the list gets a namespace, and every
//! term gets a concept id. It follows W3C SKOS. The list is a
//! `skos:ConceptScheme` and each term is a `skos:Concept`.
//!
//! A glossary is promoted to a SKOS list. Promotion changes the
//! list in place, it only goes up, and it happens once.

use std::collections::BTreeMap;

use rusqlite::params;

use crate::error::{ConexusError, Result};
use crate::models::{
    KnowledgeBasedSystem, PromotionPreview, PromotionProblem, PromotionRequest, ProposedConcept,
    Term, LIMIT_CONCEPT_ID, LIMIT_NAMESPACE, LIMIT_PREFIX, OBJECT_KNOWLEDGE_BASED_SYSTEM,
    OBJECT_TERM, PROBLEM_CONCEPT_ID, PROBLEM_NAMESPACE, PROBLEM_PREFIX, PROBLEM_SAME_CONCEPT_ID,
    PROBLEM_SAME_WORD, PROBLEM_UNKNOWN_ITEM, TYPE_SKOS, TYPE_GLOSSARY, TYPE_TAXONOMY,
};
use crate::store::Conexus;

const SKOS: &str = "http://www.w3.org/2004/02/skos/core#";

/// The rule for a prefix and for a concept id, in the words a person reads.
const ID_RULE: &str = "use lowercase letters, digits and underscores, and start with a letter";

/* ---------- the rules ---------- */

/// Lowercase letters, digits and underscores, starting with a letter.
fn is_plain_id(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}

/// Is this a namespace a SKOS list can have? It must be an
/// absolute http or https address that ends in `/` or `#`, because the address
/// of a term is the namespace with the concept id put straight on the end.
pub fn check_namespace(namespace: &str) -> std::result::Result<(), String> {
    if namespace.is_empty() {
        return Err("The namespace is empty. Give a web address, such as https://example.com/vocab/parts/".into());
    }
    if namespace.chars().count() > LIMIT_NAMESPACE {
        return Err(format!(
            "The namespace is longer than {LIMIT_NAMESPACE} characters."
        ));
    }
    let lower = namespace.to_ascii_lowercase();
    let rest = if lower.starts_with("https://") {
        &namespace["https://".len()..]
    } else if lower.starts_with("http://") {
        &namespace["http://".len()..]
    } else {
        return Err("The namespace must start with http:// or https://".into());
    };
    let host: &str = rest.split(['/', '#', '?']).next().unwrap_or_default();
    let host_ok = !host.is_empty()
        && host
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | ':' | '[' | ']'));
    if !host_ok {
        return Err("The namespace has no host name after http:// or https://".into());
    }
    // Characters an address cannot hold as they are. They would also break
    // the Turtle file, where the namespace sits between angle brackets.
    let bad = |ch: char| {
        ch.is_whitespace()
            || ch.is_control()
            || matches!(ch, '<' | '>' | '"' | '{' | '}' | '|' | '^' | '`' | '\\')
    };
    if namespace.chars().any(bad) {
        return Err("The namespace has a space or a character that an address cannot hold.".into());
    }
    if !(namespace.ends_with('/') || namespace.ends_with('#')) {
        return Err("The namespace must end in / or #".into());
    }
    if namespace.matches('#').count() > 1 || (namespace.contains('#') && !namespace.ends_with('#'))
    {
        return Err("The namespace can hold # only as its last character.".into());
    }
    Ok(())
}

/// Is this a prefix a SKOS list can have?
pub fn check_prefix(prefix: &str) -> std::result::Result<(), String> {
    if prefix.is_empty() {
        return Err("The prefix is empty. Give a short name, such as parts".into());
    }
    if prefix.chars().count() > LIMIT_PREFIX {
        return Err(format!("The prefix is longer than {LIMIT_PREFIX} characters."));
    }
    if !is_plain_id(prefix) {
        return Err(format!("The prefix is not in the right form: {ID_RULE}."));
    }
    // The export uses this prefix for the SKOS words themselves.
    if prefix == "skos" {
        return Err("The prefix skos is taken by the SKOS standard. Use another.".into());
    }
    Ok(())
}

/// Is this a concept id a term can have? The error is the reason, with no
/// name in front, so each caller can say which term it is about.
pub fn check_concept_id(concept_id: &str) -> std::result::Result<(), String> {
    if concept_id.is_empty() {
        return Err("it is empty".into());
    }
    if concept_id.chars().count() > LIMIT_CONCEPT_ID {
        return Err(format!("it is longer than {LIMIT_CONCEPT_ID} characters"));
    }
    if !is_plain_id(concept_id) {
        return Err(ID_RULE.into());
    }
    Ok(())
}

/// Make a concept id from a word: "Bank transaction" becomes
/// `bank_transaction`. Letters go to lowercase, common accented letters lose
/// the accent, an apostrophe is dropped, and anything else becomes one
/// underscore. The result may still be refused by `check_concept_id`: a word
/// with no letters gives an empty id, and "3D model" gives one that starts
/// with a digit. Those are for a person to decide, because the id is for good.
pub fn concept_id_from_word(word: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for ch in word.chars().flat_map(char::to_lowercase) {
        let plain: &str = match ch {
            'a'..='z' | '0'..='9' => {
                if gap && !out.is_empty() {
                    out.push('_');
                }
                gap = false;
                out.push(ch);
                continue;
            }
            '\'' | '\u{2019}' => continue,
            '\u{e0}'..='\u{e5}' => "a",
            '\u{e6}' => "ae",
            '\u{e7}' => "c",
            '\u{e8}'..='\u{eb}' => "e",
            '\u{ec}'..='\u{ef}' => "i",
            '\u{f1}' => "n",
            '\u{f2}'..='\u{f6}' | '\u{f8}' => "o",
            '\u{f9}'..='\u{fc}' => "u",
            '\u{fd}' | '\u{ff}' => "y",
            '\u{df}' => "ss",
            '\u{153}' => "oe",
            _ => {
                gap = true;
                continue;
            }
        };
        if gap && !out.is_empty() {
            out.push('_');
        }
        gap = false;
        out.push_str(plain);
    }
    out.chars().take(LIMIT_CONCEPT_ID).collect()
}

/// Are two names the same name? Capital letters and space around the name do
/// not make a new name.
pub fn same_label(left: &str, right: &str) -> bool {
    left.trim().to_lowercase() == right.trim().to_lowercase()
}

/* ---------- promotion ---------- */

impl Conexus {
    /// Say what a promotion would do, and every problem that blocks it. This
    /// is the dry run. It reads and it changes nothing.
    pub fn preview_promotion(
        &self,
        system_id: &str,
        request: &PromotionRequest,
    ) -> Result<PromotionPreview> {
        let system = self.get_system(system_id)?;
        if system.system_type == TYPE_SKOS {
            return Err(ConexusError::AlreadyPromoted);
        }
        // A taxonomy is a tree over a glossary. The glossary holds the terms,
        // so the glossary is the list that is promoted.
        if system.system_type == TYPE_TAXONOMY {
            return Err(ConexusError::Invalid(
                "type",
                "a taxonomy is not promoted. Promote the glossary it takes its terms from".into(),
            ));
        }
        if system.system_type != TYPE_GLOSSARY {
            return Err(ConexusError::NotGlossary);
        }

        let namespace = request.namespace.trim().to_string();
        let prefix = request.prefix.trim().to_string();
        let mut problems: Vec<PromotionProblem> = Vec::new();
        let list_problem = |kind: &str, message: String| PromotionProblem {
            kind: kind.to_string(),
            message,
            item_ids: Vec::new(),
            words: Vec::new(),
        };

        match check_namespace(&namespace) {
            Err(why) => problems.push(list_problem(PROBLEM_NAMESPACE, why)),
            Ok(()) => {
                // The namespace is the address of the list itself, so two
                // lists cannot have the same one.
                let holder = self.list_systems()?.into_iter().find(|other| {
                    other.id != system.id && other.namespace.as_deref() == Some(namespace.as_str())
                });
                if let Some(holder) = holder {
                    problems.push(list_problem(
                        PROBLEM_NAMESPACE,
                        format!(
                            "The namespace is already the namespace of {}. Each list needs its own.",
                            holder.knowledge_based_system_name
                        ),
                    ));
                }
            }
        }
        if let Err(why) = check_prefix(&prefix) {
            problems.push(list_problem(PROBLEM_PREFIX, why));
        }

        let terms = self.list_terms(system_id)?;
        for item_id in request.concept_ids.keys() {
            if !terms.iter().any(|term| &term.id == item_id) {
                problems.push(PromotionProblem {
                    kind: PROBLEM_UNKNOWN_ITEM.to_string(),
                    message: format!("A concept id was sent for {item_id}, which is not a term in this list."),
                    item_ids: vec![item_id.clone()],
                    words: Vec::new(),
                });
            }
        }

        let mut concepts = Vec::with_capacity(terms.len());
        for term in &terms {
            let concept_id = match request.concept_ids.get(&term.id) {
                Some(chosen) => chosen.trim().to_string(),
                None => concept_id_from_word(&term.word),
            };
            if let Err(why) = check_concept_id(&concept_id) {
                problems.push(PromotionProblem {
                    kind: PROBLEM_CONCEPT_ID.to_string(),
                    message: format!("The concept id for {} cannot be used: {why}.", term.word),
                    item_ids: vec![term.id.clone()],
                    words: vec![term.word.clone()],
                });
            }
            concepts.push(ProposedConcept {
                item_id: term.id.clone(),
                word: term.word.clone(),
                notation: format!("{prefix}.{concept_id}"),
                uri: format!("{namespace}{concept_id}"),
                concept_id,
            });
        }

        // Two terms with one concept id. Every term in the clash is named.
        let mut by_concept: BTreeMap<&str, Vec<&ProposedConcept>> = BTreeMap::new();
        for concept in &concepts {
            if !concept.concept_id.is_empty() {
                by_concept.entry(&concept.concept_id).or_default().push(concept);
            }
        }
        for (concept_id, group) in by_concept {
            if group.len() > 1 {
                let words: Vec<String> = group.iter().map(|c| c.word.clone()).collect();
                problems.push(PromotionProblem {
                    kind: PROBLEM_SAME_CONCEPT_ID.to_string(),
                    message: format!(
                        "{} have the same concept id, {concept_id}. Give each one its own.",
                        words.join(" and ")
                    ),
                    item_ids: group.iter().map(|c| c.item_id.clone()).collect(),
                    words,
                });
            }
        }

        // Two terms with one word. The store already stops the same word
        // twice, letter for letter. This finds the pairs that only differ by
        // capital letters or by space around them.
        let mut by_word: BTreeMap<String, Vec<&Term>> = BTreeMap::new();
        for term in &terms {
            by_word
                .entry(term.word.trim().to_lowercase())
                .or_default()
                .push(term);
        }
        for group in by_word.into_values() {
            if group.len() > 1 {
                let words: Vec<String> = group.iter().map(|t| t.word.clone()).collect();
                problems.push(PromotionProblem {
                    kind: PROBLEM_SAME_WORD.to_string(),
                    message: format!(
                        "{} are the same word. Change one, or delete one.",
                        words.join(" and ")
                    ),
                    item_ids: group.iter().map(|t| t.id.clone()).collect(),
                    words,
                });
            }
        }

        Ok(PromotionPreview {
            system_id: system.id,
            to: TYPE_SKOS.to_string(),
            namespace,
            prefix,
            concepts,
            can_promote: problems.is_empty(),
            problems,
        })
    }

    /// Promote a glossary to a SKOS list.
    ///
    /// The list changes in place. It keeps its id and its terms keep their
    /// ids, so nothing that points at them breaks. No status changes: a draft
    /// stays a draft. The promotion is one saved change: the list and every
    /// term get a new version with the name of whoever did it. If anything
    /// blocks the promotion, nothing is written and the error holds the
    /// preview that names each problem.
    pub fn promote_to_skos(
        &self,
        system_id: &str,
        request: &PromotionRequest,
        user_id: Option<&str>,
    ) -> Result<KnowledgeBasedSystem> {
        let preview = self.preview_promotion(system_id, request)?;
        if !preview.can_promote {
            return Err(ConexusError::PromotionBlocked(Box::new(preview)));
        }

        // All of it or none of it.
        let tx = self.conn.unchecked_transaction()?;
        self.conn.execute(
            "UPDATE knowledge_based_system SET type = ?1, namespace = ?2, prefix = ?3
             WHERE id = ?4",
            params![
                TYPE_SKOS,
                preview.namespace,
                preview.prefix,
                system_id
            ],
        )?;
        for concept in &preview.concepts {
            self.conn.execute(
                "UPDATE term SET concept_id = ?1, notation = ?2 WHERE id = ?3 AND system_id = ?4",
                params![concept.concept_id, concept.notation, concept.item_id, system_id],
            )?;
            self.mark_concept_id_used(system_id, &concept.concept_id, &concept.item_id)?;
        }
        let system = self.get_system(system_id)?;
        self.record_version(
            &system.id,
            OBJECT_KNOWLEDGE_BASED_SYSTEM,
            serde_json::to_string(&system)?,
            user_id,
        )?;
        for term in self.list_terms(system_id)? {
            self.record_version(&term.id, OBJECT_TERM, serde_json::to_string(&term)?, user_id)?;
        }
        tx.commit()?;
        Ok(system)
    }

    /* ---------- export ---------- */

    /// A SKOS list as a SKOS file in Turtle. The list is the
    /// concept scheme. A term with no parent is a concept at the top of it. A
    /// term with a parent names the parent as its broader concept. Labels and definitions carry the language of the
    /// list.
    pub fn export_turtle(&self, system_id: &str) -> Result<String> {
        let system = self.get_system(system_id)?;
        let (Some(namespace), Some(prefix)) = (&system.namespace, &system.prefix) else {
            return Err(ConexusError::NotSkos);
        };
        if system.system_type != TYPE_SKOS {
            return Err(ConexusError::NotSkos);
        }
        let mut concepts: Vec<(String, Term)> = self
            .list_terms(system_id)?
            .into_iter()
            .filter_map(|term| term.concept_id.clone().map(|id| (id, term)))
            .collect();
        concepts.sort_by(|left, right| left.0.cmp(&right.0));

        let lang = language_tag(&system.supported_language);
        let mut out = String::new();
        out.push_str(&format!("@prefix skos: <{SKOS}> .\n"));
        out.push_str(&format!("@prefix {prefix}: <{namespace}> .\n\n"));

        let mut scheme = vec![format!(
            "skos:prefLabel {}",
            literal(&system.knowledge_based_system_name, &lang)
        )];
        if !system.description.trim().is_empty() {
            scheme.push(format!(
                "skos:definition {}",
                literal(&system.description, &lang)
            ));
        }
        // The concept id of each term, so a term can name its parent.
        let concept_of: std::collections::HashMap<String, String> = concepts
            .iter()
            .map(|(concept_id, term)| (term.id.clone(), concept_id.clone()))
            .collect();
        let broader = |term: &Term| -> Option<&String> {
            term.parent_id.as_ref().and_then(|id| concept_of.get(id))
        };
        let tops: Vec<String> = concepts
            .iter()
            .filter(|(_, term)| broader(term).is_none())
            .map(|(concept_id, _)| format!("{prefix}:{concept_id}"))
            .collect();
        if !tops.is_empty() {
            scheme.push(format!("skos:hasTopConcept {}", tops.join(", ")));
        }
        out.push_str(&format!(
            "{prefix}: a skos:ConceptScheme ;\n    {} .\n",
            scheme.join(" ;\n    ")
        ));

        for (concept_id, term) in &concepts {
            let mut lines = vec![format!("skos:inScheme {prefix}:")];
            match broader(term) {
                Some(parent) => lines.push(format!("skos:broader {prefix}:{parent}")),
                None => lines.push(format!("skos:topConceptOf {prefix}:")),
            }
            lines.push(format!("skos:prefLabel {}", literal(&term.word, &lang)));
            for label in &term.alt_labels {
                lines.push(format!("skos:altLabel {}", literal(label, &lang)));
            }
            if let Some(notation) = &term.notation {
                lines.push(format!("skos:notation {}", literal(notation, "")));
            }
            lines.push(format!(
                "skos:definition {}",
                literal(&term.definition, &lang)
            ));
            out.push_str(&format!(
                "\n{prefix}:{concept_id} a skos:Concept ;\n    {} .\n",
                lines.join(" ;\n    ")
            ));
        }
        Ok(out)
    }
}

/// The language of the list as a Turtle language tag, with the `@` in front.
/// A language that is not in the form a tag takes gives no tag, so the file
/// still parses.
fn language_tag(language: &str) -> String {
    let language = language.trim();
    let part_ok = |part: &str, letters_only: bool| {
        !part.is_empty()
            && part.chars().all(|ch| {
                if letters_only {
                    ch.is_ascii_alphabetic()
                } else {
                    ch.is_ascii_alphanumeric()
                }
            })
    };
    let mut parts = language.split('-');
    let first_ok = parts.next().is_some_and(|part| part_ok(part, true));
    if first_ok && parts.all(|part| part_ok(part, false)) {
        format!("@{language}")
    } else {
        String::new()
    }
}

/// Text as a Turtle string, with the characters Turtle cannot hold as they are
/// written as escapes.
fn literal(text: &str, lang: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2 + lang.len());
    out.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04X}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out.push_str(lang);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_becomes_a_concept_id() {
        assert_eq!(concept_id_from_word("Bank transaction"), "bank_transaction");
        assert_eq!(concept_id_from_word("  Profit & Loss  "), "profit_loss");
        assert_eq!(concept_id_from_word("Owner's draw"), "owners_draw");
        assert_eq!(concept_id_from_word("Caf\u{e9} cr\u{e8}me"), "cafe_creme");
        assert_eq!(concept_id_from_word("1099-NEC"), "1099_nec");
        assert_eq!(concept_id_from_word("!!!"), "");
    }

    #[test]
    fn a_concept_id_starts_with_a_letter() {
        assert!(check_concept_id("bank_transaction").is_ok());
        assert!(check_concept_id("a1").is_ok());
        assert!(check_concept_id("1099_nec").is_err());
        assert!(check_concept_id("Bank").is_err());
        assert!(check_concept_id("bank-transaction").is_err());
        assert!(check_concept_id("").is_err());
    }

    #[test]
    fn a_namespace_is_an_absolute_address_that_ends_in_a_slash_or_a_hash() {
        assert!(check_namespace("https://periscoped.io/vocab/quickbooks/").is_ok());
        assert!(check_namespace("http://example.com/vocab#").is_ok());
        assert!(check_namespace("https://periscoped.io/vocab/quickbooks").is_err());
        assert!(check_namespace("ftp://example.com/vocab/").is_err());
        assert!(check_namespace("/vocab/quickbooks/").is_err());
        assert!(check_namespace("https:///vocab/").is_err());
        assert!(check_namespace("https://example.com/my vocab/").is_err());
        assert!(check_namespace("https://example.com/a#b#").is_err());
        assert!(check_namespace("").is_err());
    }

    #[test]
    fn a_prefix_is_a_short_plain_name() {
        assert!(check_prefix("quickbooks").is_ok());
        assert!(check_prefix("qb_2").is_ok());
        assert!(check_prefix("QuickBooks").is_err());
        assert!(check_prefix("2qb").is_err());
        assert!(check_prefix("skos").is_err());
        assert!(check_prefix("").is_err());
    }

    #[test]
    fn text_is_escaped_for_turtle() {
        assert_eq!(literal("say \"hi\"\n", "@en"), "\"say \\\"hi\\\"\\n\"@en");
        assert_eq!(language_tag("en"), "@en");
        assert_eq!(language_tag("en-GB"), "@en-GB");
        assert_eq!(language_tag("not a tag"), "");
    }
}
