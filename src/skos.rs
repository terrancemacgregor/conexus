//! The second knowledge type: a concept scheme, after W3C SKOS.
//!
//! A concept scheme holds a tree of concepts. Each concept has one preferred
//! label, any number of alternative labels up to a limit, an optional
//! definition, and at most one broader concept above it. SKOS allows a concept
//! more than one broader concept. Conexus allows one, which keeps the tree a
//! tree. Only the broader link is stored; narrower is worked out from it, the
//! way SKOS defines narrower as the inverse of broader.
//!
//! A scheme may name its levels, top first, such as Component, Feature,
//! Subfeature. A concept's level comes from how deep it sits, so it can never
//! disagree with the tree, and nothing may sit below the last level.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::error::{ConexusError, Result};
use crate::models::{
    Concept, ConceptChange, ConceptNode, KnowledgeBasedSystem, LIFECYCLE_DEPRECATION_ID,
    LIFECYCLE_PUBLISHED_ID, LIMIT_ALT_LABELS, LIMIT_BASE_URL, LIMIT_DEFINITION, LIMIT_LABEL,
    LIMIT_LEVELS, LIMIT_NAME, OBJECT_CONCEPT, OBJECT_KNOWLEDGE_BASED_SYSTEM, TYPE_CONCEPT_SCHEME,
};
use crate::store::{needed, optional, Conexus};

const CONCEPT_COLUMNS: &str =
    "id, system_id, pref_label, definition, broader_id, lifecycle_status_id";

fn concept_from_row(row: &rusqlite::Row) -> rusqlite::Result<Concept> {
    Ok(Concept {
        id: row.get(0)?,
        system_id: row.get(1)?,
        pref_label: row.get(2)?,
        alt_labels: Vec::new(),
        definition: row.get(3)?,
        broader_id: row.get(4)?,
        lifecycle_status_id: row.get(5)?,
    })
}

/// True when SQLite refused a row because a unique rule was broken, as opposed
/// to a missing row it points at.
fn is_unique_violation(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(info, _)
            if info.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
                || info.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY
    )
}

/// Check a set of alternative labels and drop repeats, keeping the first.
fn clean_alt_labels(pref_label: &str, alt_labels: &[String]) -> Result<Vec<String>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for label in alt_labels {
        needed("alternative label", label, LIMIT_LABEL)?;
        if label == pref_label {
            return Err(ConexusError::LabelClash);
        }
        if seen.insert(label.clone()) {
            out.push(label.clone());
        }
    }
    if out.len() > LIMIT_ALT_LABELS {
        return Err(ConexusError::TooMany("alternative labels", LIMIT_ALT_LABELS));
    }
    Ok(out)
}

/// The shape of one scheme's tree: who sits under whom.
struct Shape {
    parent: HashMap<String, Option<String>>,
    children: HashMap<String, Vec<String>>,
}

impl Shape {
    /// How deep a concept sits. A top concept is 1.
    fn depth(&self, id: &str) -> usize {
        let mut depth = 1;
        let mut at = id.to_string();
        let mut guard = 0;
        while let Some(Some(up)) = self.parent.get(&at) {
            depth += 1;
            at = up.clone();
            guard += 1;
            if guard > self.parent.len() {
                break;
            }
        }
        depth
    }

    /// How many levels a concept and everything under it fill. A concept with
    /// nothing under it is 1.
    fn height(&self, id: &str) -> usize {
        1 + self
            .children
            .get(id)
            .map(|kids| kids.iter().map(|kid| self.height(kid)).max().unwrap_or(0))
            .unwrap_or(0)
    }

    /// True when `maybe_below` is `id` itself or sits somewhere under it.
    fn is_at_or_below(&self, maybe_below: &str, id: &str) -> bool {
        let mut at = Some(maybe_below.to_string());
        let mut guard = 0;
        while let Some(here) = at {
            if here == id {
                return true;
            }
            at = self.parent.get(&here).cloned().flatten();
            guard += 1;
            if guard > self.parent.len() + 1 {
                break;
            }
        }
        false
    }

    fn deepest(&self) -> usize {
        self.parent.keys().map(|id| self.depth(id)).max().unwrap_or(0)
    }
}

impl Conexus {
    /// The system, if it is a concept scheme. Anything else is refused.
    pub fn require_concept_scheme(&self, system_id: &str) -> Result<KnowledgeBasedSystem> {
        let system = self.get_system(system_id)?;
        if system.system_type != TYPE_CONCEPT_SCHEME {
            return Err(ConexusError::NotConceptScheme);
        }
        Ok(system)
    }

    fn shape(&self, system_id: &str) -> Result<Shape> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, broader_id FROM concept WHERE system_id = ?1")?;
        let rows = stmt.query_map(params![system_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })?;
        let mut parent = HashMap::new();
        let mut children: HashMap<String, Vec<String>> = HashMap::new();
        for row in rows {
            let (id, up) = row?;
            if let Some(up) = &up {
                children.entry(up.clone()).or_default().push(id.clone());
            }
            parent.insert(id, up);
        }
        Ok(Shape { parent, children })
    }

    fn alt_labels_of(&self, concept_id: &str) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT label FROM concept_alt_label WHERE concept_id = ?1 ORDER BY position",
        )?;
        let rows = stmt.query_map(params![concept_id], |row| row.get(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    fn write_alt_labels(&self, concept_id: &str, labels: &[String]) -> Result<()> {
        self.conn.execute(
            "DELETE FROM concept_alt_label WHERE concept_id = ?1",
            params![concept_id],
        )?;
        for (position, label) in labels.iter().enumerate() {
            self.conn.execute(
                "INSERT INTO concept_alt_label (concept_id, label, position) VALUES (?1, ?2, ?3)",
                params![concept_id, label, position as i64],
            )?;
        }
        Ok(())
    }

    fn with_alt_labels(&self, mut concepts: Vec<Concept>) -> Result<Vec<Concept>> {
        for concept in concepts.iter_mut() {
            concept.alt_labels = self.alt_labels_of(&concept.id)?;
        }
        Ok(concepts)
    }

    fn query_concepts(&self, sql: &str, args: &[&dyn rusqlite::ToSql]) -> Result<Vec<Concept>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(args, concept_from_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        self.with_alt_labels(out)
    }

    /// A lifecycle id that is not in the lookup table is refused as not found,
    /// rather than left for SQLite to reject with a less useful message.
    fn check_lifecycle(&self, lifecycle_status_id: &str) -> Result<()> {
        self.lifecycle_name(lifecycle_status_id).map(|_| ())
    }

    /// Check that `concept_id` (or a new concept, when `None`) may sit under
    /// `broader_id`. Refuses a parent outside the scheme, a loop, and a place
    /// below the last level.
    fn check_placement(
        &self,
        system: &KnowledgeBasedSystem,
        concept_id: Option<&str>,
        broader_id: Option<&str>,
    ) -> Result<()> {
        let shape = self.shape(&system.id)?;
        let height = concept_id.map(|id| shape.height(id)).unwrap_or(1);
        let parent_depth = match broader_id {
            None => 0,
            Some(up) => {
                if !shape.parent.contains_key(up) {
                    return Err(ConexusError::NotFound);
                }
                if let Some(id) = concept_id {
                    if shape.is_at_or_below(up, id) {
                        return Err(ConexusError::Loop);
                    }
                }
                shape.depth(up)
            }
        };
        if !system.levels.is_empty() && parent_depth + height > system.levels.len() {
            return Err(ConexusError::TooDeep);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_concept(
        &self,
        system_id: &str,
        pref_label: &str,
        alt_labels: &[String],
        definition: &str,
        broader_id: Option<&str>,
        lifecycle_status_id: &str,
        user_id: Option<&str>,
    ) -> Result<Concept> {
        let system = self.require_concept_scheme(system_id)?;
        needed("preferred label", pref_label, LIMIT_LABEL)?;
        let alt_labels = clean_alt_labels(pref_label, alt_labels)?;
        optional("definition", definition, LIMIT_DEFINITION)?;
        self.check_lifecycle(lifecycle_status_id)?;
        self.check_placement(&system, None, broader_id)?;
        let id = Uuid::new_v4().to_string();
        let insert = self.conn.execute(
            "INSERT INTO concept (id, system_id, pref_label, definition, broader_id, lifecycle_status_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, system_id, pref_label, definition, broader_id, lifecycle_status_id],
        );
        match insert {
            Ok(_) => {}
            Err(error) if is_unique_violation(&error) => return Err(ConexusError::DuplicateLabel),
            Err(error) => return Err(error.into()),
        }
        self.write_alt_labels(&id, &alt_labels)?;
        let concept = self.get_concept(system_id, &id)?;
        self.record_version(
            &concept.id,
            OBJECT_CONCEPT,
            serde_json::to_string(&concept)?,
            user_id,
        )?;
        Ok(concept)
    }

    pub fn get_concept(&self, system_id: &str, concept_id: &str) -> Result<Concept> {
        let concept = self
            .conn
            .query_row(
                &format!("SELECT {CONCEPT_COLUMNS} FROM concept WHERE id = ?1 AND system_id = ?2"),
                params![concept_id, system_id],
                concept_from_row,
            )
            .optional()?
            .ok_or(ConexusError::NotFound)?;
        Ok(self.with_alt_labels(vec![concept])?.remove(0))
    }

    /// Every concept in a scheme, by preferred label, ignoring capitals.
    pub fn list_concepts(&self, system_id: &str) -> Result<Vec<Concept>> {
        self.require_concept_scheme(system_id)?;
        self.query_concepts(
            &format!(
                "SELECT {CONCEPT_COLUMNS} FROM concept WHERE system_id = ?1
                 ORDER BY pref_label COLLATE NOCASE, pref_label"
            ),
            &[&system_id],
        )
    }

    /// The concepts directly under one concept, or the top concepts when
    /// `broader_id` is `None`.
    pub fn narrower_concepts(&self, system_id: &str, broader_id: Option<&str>) -> Result<Vec<Concept>> {
        self.require_concept_scheme(system_id)?;
        match broader_id {
            Some(up) => {
                self.get_concept(system_id, up)?;
                self.query_concepts(
                    &format!(
                        "SELECT {CONCEPT_COLUMNS} FROM concept WHERE system_id = ?1 AND broader_id = ?2
                         ORDER BY pref_label COLLATE NOCASE, pref_label"
                    ),
                    &[&system_id, &up],
                )
            }
            None => self.query_concepts(
                &format!(
                    "SELECT {CONCEPT_COLUMNS} FROM concept WHERE system_id = ?1 AND broader_id IS NULL
                     ORDER BY pref_label COLLATE NOCASE, pref_label"
                ),
                &[&system_id],
            ),
        }
    }

    /// Every concept that answers to a label: the one whose preferred label it
    /// is first, then any that carry it as an alternative label.
    pub fn find_concepts_by_label(&self, system_id: &str, label: &str) -> Result<Vec<Concept>> {
        self.require_concept_scheme(system_id)?;
        self.query_concepts(
            &format!(
                "SELECT {CONCEPT_COLUMNS} FROM concept c WHERE system_id = ?1 AND (
                    pref_label = ?2
                    OR EXISTS (SELECT 1 FROM concept_alt_label a
                               WHERE a.concept_id = c.id AND a.label = ?2))
                 ORDER BY pref_label <> ?2, pref_label COLLATE NOCASE"
            ),
            &[&system_id, &label],
        )
    }

    pub fn update_concept(
        &self,
        system_id: &str,
        concept_id: &str,
        change: &ConceptChange,
        user_id: Option<&str>,
    ) -> Result<Concept> {
        let system = self.require_concept_scheme(system_id)?;
        let current = self.get_concept(system_id, concept_id)?;
        if let Some(label) = &change.pref_label {
            needed("preferred label", label, LIMIT_LABEL)?;
        }
        if let Some(definition) = &change.definition {
            optional("definition", definition, LIMIT_DEFINITION)?;
        }
        if let Some(lifecycle) = &change.lifecycle_status_id {
            self.check_lifecycle(lifecycle)?;
        }
        let pref_label = change.pref_label.as_ref().unwrap_or(&current.pref_label);
        let alt_labels = clean_alt_labels(
            pref_label,
            change.alt_labels.as_ref().unwrap_or(&current.alt_labels),
        )?;
        let definition = change.definition.as_ref().unwrap_or(&current.definition);
        let lifecycle = change
            .lifecycle_status_id
            .as_ref()
            .unwrap_or(&current.lifecycle_status_id);
        let broader_id = match &change.broader_id {
            Some(up) => up.clone(),
            None => current.broader_id.clone(),
        };
        if broader_id != current.broader_id {
            self.check_placement(&system, Some(concept_id), broader_id.as_deref())?;
        }
        let update = self.conn.execute(
            "UPDATE concept SET pref_label = ?1, definition = ?2, broader_id = ?3, lifecycle_status_id = ?4
             WHERE id = ?5 AND system_id = ?6",
            params![pref_label, definition, broader_id, lifecycle, concept_id, system_id],
        );
        match update {
            Ok(0) => return Err(ConexusError::NotFound),
            Ok(_) => {}
            Err(error) if is_unique_violation(&error) => return Err(ConexusError::DuplicateLabel),
            Err(error) => return Err(error.into()),
        }
        self.write_alt_labels(concept_id, &alt_labels)?;
        let concept = self.get_concept(system_id, concept_id)?;
        self.record_version(
            &concept.id,
            OBJECT_CONCEPT,
            serde_json::to_string(&concept)?,
            user_id,
        )?;
        Ok(concept)
    }

    /// Delete one concept. A concept with concepts under it is refused, so a
    /// slip never takes a whole branch with it.
    pub fn delete_concept(&self, system_id: &str, concept_id: &str, user_id: Option<&str>) -> Result<()> {
        self.require_concept_scheme(system_id)?;
        let concept = self.get_concept(system_id, concept_id)?;
        let under: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM concept WHERE broader_id = ?1",
            params![concept_id],
            |row| row.get(0),
        )?;
        if under > 0 {
            return Err(ConexusError::HasNarrower);
        }
        self.record_version(
            &concept.id,
            OBJECT_CONCEPT,
            serde_json::to_string(&concept)?,
            user_id,
        )?;
        self.conn.execute(
            "DELETE FROM concept WHERE id = ?1 AND system_id = ?2",
            params![concept_id, system_id],
        )?;
        Ok(())
    }

    /// Put a concept back the way an earlier version had it. If the concept it
    /// sat under is gone, it comes back as a top concept.
    pub(crate) fn restore_concept(&self, mut concept: Concept, user_id: Option<&str>) -> Result<()> {
        let system = self.require_concept_scheme(&concept.system_id)?;
        if let Some(up) = &concept.broader_id {
            if self.get_concept(&concept.system_id, up).is_err() {
                concept.broader_id = None;
            }
        }
        match self.get_concept(&concept.system_id, &concept.id) {
            Ok(_) => {
                self.update_concept(
                    &concept.system_id,
                    &concept.id,
                    &ConceptChange {
                        pref_label: Some(concept.pref_label.clone()),
                        alt_labels: Some(concept.alt_labels.clone()),
                        definition: Some(concept.definition.clone()),
                        broader_id: Some(concept.broader_id.clone()),
                        lifecycle_status_id: Some(concept.lifecycle_status_id.clone()),
                    },
                    user_id,
                )?;
            }
            Err(ConexusError::NotFound) => {
                let alt_labels = clean_alt_labels(&concept.pref_label, &concept.alt_labels)?;
                self.check_placement(&system, None, concept.broader_id.as_deref())?;
                let insert = self.conn.execute(
                    "INSERT INTO concept (id, system_id, pref_label, definition, broader_id, lifecycle_status_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        concept.id,
                        concept.system_id,
                        concept.pref_label,
                        concept.definition,
                        concept.broader_id,
                        concept.lifecycle_status_id
                    ],
                );
                match insert {
                    Ok(_) => {}
                    Err(error) if is_unique_violation(&error) => {
                        return Err(ConexusError::DuplicateLabel)
                    }
                    Err(error) => return Err(error.into()),
                }
                self.write_alt_labels(&concept.id, &alt_labels)?;
                let restored = self.get_concept(&concept.system_id, &concept.id)?;
                self.record_version(
                    &restored.id,
                    OBJECT_CONCEPT,
                    serde_json::to_string(&restored)?,
                    user_id,
                )?;
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /* ---------- levels ---------- */

    /// Check and store level names, with no version written. Refuses a list
    /// that would leave an existing concept below the last level.
    pub(crate) fn write_levels(&self, system_id: &str, levels: &[String]) -> Result<()> {
        if levels.len() > LIMIT_LEVELS {
            return Err(ConexusError::TooMany("levels", LIMIT_LEVELS));
        }
        for name in levels {
            needed("level name", name, LIMIT_NAME)?;
        }
        if !levels.is_empty() && self.shape(system_id)?.deepest() > levels.len() {
            return Err(ConexusError::TooDeep);
        }
        self.conn.execute(
            "UPDATE knowledge_based_system SET levels = ?1 WHERE id = ?2",
            params![serde_json::to_string(levels)?, system_id],
        )?;
        Ok(())
    }

    /// Name the levels of a concept scheme, top first. An empty list takes the
    /// names and the depth limit away. Saved as a new version of the system.
    pub fn set_levels(
        &self,
        system_id: &str,
        levels: &[String],
        user_id: Option<&str>,
    ) -> Result<KnowledgeBasedSystem> {
        self.require_concept_scheme(system_id)?;
        self.write_levels(system_id, levels)?;
        let system = self.get_system(system_id)?;
        self.record_version(
            &system.id,
            OBJECT_KNOWLEDGE_BASED_SYSTEM,
            serde_json::to_string(&system)?,
            user_id,
        )?;
        Ok(system)
    }

    /* ---------- the tree ---------- */

    /// The whole scheme as a tree, top concepts first, each branch in label
    /// order.
    pub fn concept_tree(&self, system_id: &str) -> Result<Vec<ConceptNode>> {
        let system = self.require_concept_scheme(system_id)?;
        let concepts = self.list_concepts(system_id)?;
        let mut under: HashMap<Option<String>, Vec<Concept>> = HashMap::new();
        for concept in concepts {
            under.entry(concept.broader_id.clone()).or_default().push(concept);
        }
        fn grow(
            under: &mut HashMap<Option<String>, Vec<Concept>>,
            parent: Option<String>,
            depth: usize,
            levels: &[String],
        ) -> Vec<ConceptNode> {
            let kids = under.remove(&parent).unwrap_or_default();
            kids.into_iter()
                .map(|concept| {
                    let narrower = grow(under, Some(concept.id.clone()), depth + 1, levels);
                    ConceptNode {
                        concept,
                        depth,
                        level: levels.get(depth - 1).cloned(),
                        narrower,
                    }
                })
                .collect()
        }
        Ok(grow(&mut under, None, 1, &system.levels))
    }

    /* ---------- SKOS in Turtle ---------- */

    /// Write one concept scheme as SKOS in Turtle.
    ///
    /// `base` is the start of every address. Left out, addresses are
    /// `urn:conexus:<scheme id>:...`, which are valid but not on the web.
    /// `published_only` leaves out drafts and anything that sits under a
    /// draft. Concepts in deprecation stay in, marked `owl:deprecated`, because
    /// a reader still needs to know that the old word is retired.
    pub fn export_turtle(
        &self,
        system_id: &str,
        base: Option<&str>,
        published_only: bool,
    ) -> Result<String> {
        let system = self.require_concept_scheme(system_id)?;
        let base = match base.map(str::trim).filter(|b| !b.is_empty()) {
            Some(base) => {
                optional("base", base, LIMIT_BASE_URL)?;
                if base.chars().any(|c| {
                    c.is_whitespace() || matches!(c, '<' | '>' | '"' | '{' | '}' | '|' | '\\' | '^' | '`')
                }) {
                    return Err(ConexusError::Invalid("base", "it holds a space or a character an address cannot"));
                }
                if !base.contains(':') {
                    return Err(ConexusError::Invalid("base", "it needs a scheme such as https:"));
                }
                base.to_string()
            }
            None => format!("urn:conexus:{}:", system.id),
        };
        let iri = |local: &str| format!("<{base}{local}>");
        let lang = language_tag(&system.supported_language);
        let lit = |text: &str| format!("\"{}\"{}", turtle_escape(text), lang);

        let tree = self.concept_tree(system_id)?;
        let mut kept: Vec<(&ConceptNode, Option<&str>)> = Vec::new();
        fn walk<'a>(
            nodes: &'a [ConceptNode],
            parent: Option<&'a str>,
            published_only: bool,
            out: &mut Vec<(&'a ConceptNode, Option<&'a str>)>,
        ) {
            for node in nodes {
                let status = node.concept.lifecycle_status_id.as_str();
                if published_only && status != LIFECYCLE_PUBLISHED_ID && status != LIFECYCLE_DEPRECATION_ID {
                    continue;
                }
                out.push((node, parent));
                walk(&node.narrower, Some(&node.concept.id), published_only, out);
            }
        }
        walk(&tree, None, published_only, &mut kept);
        let kept_ids: HashSet<&str> = kept.iter().map(|(node, _)| node.concept.id.as_str()).collect();

        let scheme = iri("scheme");
        let mut out = String::new();
        out.push_str(&format!(
            "# {} as SKOS, written by Conexus.\n\n",
            system.knowledge_based_system_name.replace(['\n', '\r'], " ")
        ));
        out.push_str("@prefix skos: <http://www.w3.org/2004/02/skos/core#> .\n");
        out.push_str("@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\n");

        out.push_str(&format!("{scheme} a skos:ConceptScheme ;\n"));
        out.push_str(&format!("    skos:prefLabel {}", lit(&system.knowledge_based_system_name)));
        if !system.description.trim().is_empty() {
            out.push_str(&format!(" ;\n    skos:definition {}", lit(&system.description)));
        }
        let tops: Vec<String> = kept
            .iter()
            .filter(|(_, parent)| parent.is_none())
            .map(|(node, _)| iri(&node.concept.id))
            .collect();
        if !tops.is_empty() {
            out.push_str(&format!(" ;\n    skos:hasTopConcept {}", tops.join(", ")));
        }
        out.push_str(" .\n");

        for (node, parent) in &kept {
            let concept = &node.concept;
            out.push_str(&format!("\n{} a skos:Concept ;\n", iri(&concept.id)));
            out.push_str(&format!("    skos:inScheme {scheme}"));
            if parent.is_none() {
                out.push_str(&format!(" ;\n    skos:topConceptOf {scheme}"));
            }
            out.push_str(&format!(" ;\n    skos:prefLabel {}", lit(&concept.pref_label)));
            for label in &concept.alt_labels {
                out.push_str(&format!(" ;\n    skos:altLabel {}", lit(label)));
            }
            if !concept.definition.trim().is_empty() {
                out.push_str(&format!(" ;\n    skos:definition {}", lit(&concept.definition)));
            }
            if let Some(up) = parent {
                out.push_str(&format!(" ;\n    skos:broader {}", iri(up)));
            }
            let down: Vec<String> = node
                .narrower
                .iter()
                .filter(|kid| kept_ids.contains(kid.concept.id.as_str()))
                .map(|kid| iri(&kid.concept.id))
                .collect();
            if !down.is_empty() {
                out.push_str(&format!(" ;\n    skos:narrower {}", down.join(", ")));
            }
            if concept.lifecycle_status_id == LIFECYCLE_DEPRECATION_ID {
                out.push_str(" ;\n    owl:deprecated true");
            }
            out.push_str(" .\n");
        }

        for (index, name) in system.levels.iter().enumerate() {
            let depth = index + 1;
            let members: Vec<String> = kept
                .iter()
                .filter(|(node, _)| node.depth == depth)
                .map(|(node, _)| iri(&node.concept.id))
                .collect();
            out.push_str(&format!("\n{} a skos:Collection ;\n", iri(&format!("level-{depth}"))));
            out.push_str(&format!("    skos:prefLabel {}", lit(name)));
            if !members.is_empty() {
                out.push_str(&format!(" ;\n    skos:member {}", members.join(", ")));
            }
            out.push_str(" .\n");
        }
        Ok(out)
    }
}

/// A language tag Turtle will take, or nothing. "en" and "en-GB" pass; a
/// language written any other way is left off rather than breaking the file.
fn language_tag(language: &str) -> String {
    let tag = language.trim();
    let mut parts = tag.split('-');
    let first_ok = parts
        .next()
        .map(|p| !p.is_empty() && p.len() <= 8 && p.chars().all(|c| c.is_ascii_alphabetic()))
        .unwrap_or(false);
    let rest_ok = parts.all(|p| !p.is_empty() && p.len() <= 8 && p.chars().all(|c| c.is_ascii_alphanumeric()));
    if first_ok && rest_ok {
        format!("@{tag}")
    } else {
        String::new()
    }
}

fn turtle_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out
}
