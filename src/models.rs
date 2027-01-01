use serde::{Deserialize, Serialize};

pub const TYPE_GLOSSARY: &str = "glossary";
/// The id the glossary had before it was called a glossary. A caller that
/// still sends it gets a glossary, and a database that still holds it is moved
/// over when it is opened.
pub const TYPE_GLOSSARY_OLD_ID: &str = "terms-list";

/// The id the SKOS type had before it was called SKOS. "Controlled
/// vocabulary" is the general name for every list of agreed terms, so it was
/// the wrong name for one step. A caller that still sends the old id gets
/// SKOS, and a database that still holds it is moved over when it is opened.
pub const TYPE_SKOS_OLD_ID: &str = "controlled-vocabulary";

/// The type id to store for the one a caller sent.
pub fn current_type_id(system_type: &str) -> &str {
    if system_type == TYPE_GLOSSARY_OLD_ID {
        TYPE_GLOSSARY
    } else if system_type == TYPE_SKOS_OLD_ID {
        TYPE_SKOS
    } else {
        system_type
    }
}
/// The type a glossary or a taxonomy is promoted to. The list has a namespace
/// and every term has a fixed id, so other software can name a term and not
/// only read it. It follows W3C SKOS.
pub const TYPE_SKOS: &str = "skos";

/// A tree over the terms of one glossary. A taxonomy is its own object. It
/// holds three things: the glossary it takes its terms from, one plain
/// sentence that says the rule the terms are grouped by, and the tree. One
/// glossary can have many taxonomies. Each one has its own sentence and its
/// own tree, and the definitions stay in the glossary.
pub const TYPE_TAXONOMY: &str = "taxonomy";

/// A list of terms that also holds the other words people use for each term,
/// and says which word is the correct one. It is its own artifact: a person
/// makes it directly, and it keeps its type when a term gets a parent.
pub const TYPE_THESAURUS: &str = "thesaurus";

/// Every knowledge type that exists holds terms. A type that is not on this
/// list answers the term routes with a conflict.
pub fn holds_terms(system_type: &str) -> bool {
    system_type == TYPE_GLOSSARY
        || system_type == TYPE_TAXONOMY
        || system_type == TYPE_THESAURUS
        || system_type == TYPE_SKOS
}

pub const OBJECT_KNOWLEDGE_BASED_SYSTEM: &str = "knowledge-based-system";
pub const OBJECT_TERM: &str = "term";
pub const OBJECT_AUTHOR: &str = "author";

/// A glossary written and owned inside this project.
pub const ORIGIN_INTERNAL: &str = "internal";
/// A glossary brought in from outside this project.
pub const ORIGIN_EXTERNAL: &str = "external";

/// An author who is one person.
pub const AUTHOR_PERSON: &str = "person";
/// An author that is an organization.
pub const AUTHOR_ORGANIZATION: &str = "organization";
/// An author that is a standards body.
pub const AUTHOR_STANDARDS_BODY: &str = "standards-body";

pub const LIFECYCLE_DRAFT_ID: &str = "00000000-0000-4000-8000-000000000001";
pub const LIFECYCLE_PUBLISHED_ID: &str = "00000000-0000-4000-8000-000000000002";
pub const LIFECYCLE_DEPRECATION_ID: &str = "00000000-0000-4000-8000-000000000003";

/// How much text each field will take, counted in characters. The server is
/// the one place these are set: it refuses anything longer, and the editor asks
/// for them at start up so a browser stops you before you get that far. They
/// are generous on purpose. The point is to keep one pasted page from breaking
/// a screen or filling a database, not to cramp anybody's writing.
pub const LIMIT_NAME: usize = 120;
/// The short description: what a knowledge system is for, in a line or two.
/// Short on purpose, because it stands in for the system wherever there is no
/// room for the detailed one.
pub const LIMIT_DESCRIPTION: usize = 240;
/// The detailed description has a page of its own, so it can run as long as
/// anybody wants to write. This number is a backstop against a runaway paste,
/// not a writing limit: it is about 40 pages of prose.
pub const LIMIT_LONG_DESCRIPTION: usize = 100_000;
/// The taxonomy hierarchy strategy: one plain sentence that says the rule a
/// taxonomy groups its terms by.
pub const LIMIT_STRATEGY: usize = 240;
pub const LIMIT_LANGUAGE: usize = 32;
pub const LIMIT_WORD: usize = 120;
pub const LIMIT_DEFINITION: usize = 4000;
/// What a SKOS list adds. The namespace is a web address, the
/// prefix is the short name that stands for it, and a concept id is the last
/// part of the address of one term.
pub const LIMIT_NAMESPACE: usize = 400;
pub const LIMIT_PREFIX: usize = 32;
pub const LIMIT_CONCEPT_ID: usize = 120;
pub const LIMIT_NOTATION: usize = 160;
/// One other name for a term, and how many of them one term holds.
pub const LIMIT_ALT_LABEL: usize = 120;
pub const LIMIT_ALT_LABELS: usize = 20;
pub const LIMIT_USER: usize = 120;
/// How much of a document the extract tool will read at once. About 100 pages.
/// A bigger file is refused before any of it is sent to a model, so nobody pays
/// for a mistake and no giant paste sits in memory.
pub const LIMIT_DOCUMENT: usize = 400_000;
/// A web address for a model service, and the name of a model on it.
pub const LIMIT_BASE_URL: usize = 400;
pub const LIMIT_MODEL: usize = 120;
pub const LIMIT_API_KEY: usize = 400;
/// The name of an author, and a short note about that author.
pub const LIMIT_AUTHOR_NAME: usize = 120;
pub const LIMIT_AUTHOR_NOTES: usize = 240;
/// A source URL or citation string on a glossary.
pub const LIMIT_SOURCE_URL: usize = 400;
pub const LIMIT_SOURCE_PUBLISHER: usize = 120;
pub const LIMIT_SOURCE_REFERENCE: usize = 400;

pub const LIFECYCLE_DRAFT: &str = "draft";
pub const LIFECYCLE_PUBLISHED: &str = "published";
pub const LIFECYCLE_DEPRECATION: &str = "deprecation";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifecycleStatus {
    pub id: String,
    pub lifecycle_status_name: String,
}

/// One ready-made taxonomy hierarchy strategy. A person can select one for a
/// taxonomy, or write a sentence of their own. A person can add to the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyChoice {
    pub id: String,
    /// The short name on the button, such as "By function".
    pub name: String,
    /// The plain sentence that says the grouping rule.
    pub sentence: String,
}

/// The choices a new database starts with: a name and a sentence for each.
pub const STRATEGY_CHOICES: [(&str, &str); 5] = [
    ("By function", "Terms are grouped by the function each thing does."),
    ("By material", "Terms are grouped by the material each thing is made of."),
    ("By form", "Terms are grouped by the shape or the structure of each thing."),
    ("By process", "Terms are grouped by how each thing is made or used."),
    ("By audience", "Terms are grouped by the people who use each thing."),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeBasedSystem {
    pub id: String,
    pub knowledge_based_system_name: String,
    /// The short description: what this set of words is for. May be empty.
    /// Versions written before this field existed have no description, so it
    /// reads back as empty rather than failing.
    #[serde(default)]
    pub description: String,
    /// The detailed description: who agreed these words, how they are meant to
    /// be used, and anything else a reader needs. May be empty, and may be long.
    #[serde(default)]
    pub long_description: String,
    #[serde(rename = "type")]
    pub system_type: String,
    pub supported_language: String,
    pub lifecycle_status_id: String,
    /// The web address every term address starts with, and the address of the
    /// list itself. Set once, by promotion, and never changed after that. A
    /// glossary has none.
    #[serde(default)]
    pub namespace: Option<String>,
    /// The short name that stands for the namespace in a notation and in
    /// Turtle. A glossary has none.
    #[serde(default)]
    pub prefix: Option<String>,
    /// True when a person put the list away. An archived list keeps its terms
    /// and its history. It is not deleted, and a person can restore it.
    #[serde(default)]
    pub archived: bool,
    /// The glossary a taxonomy takes its terms from. Only a taxonomy has one.
    #[serde(default)]
    pub glossary_id: Option<String>,
    /// One plain sentence that says the rule a taxonomy groups its terms by.
    /// Only a taxonomy has one.
    #[serde(default)]
    pub taxonomy_hierarchy_strategy: Option<String>,
    /// Whether this list is written inside the project (`internal`) or brought
    /// in from outside (`external`). Older rows read back as internal.
    #[serde(default = "default_origin")]
    pub origin: String,
    /// Who wrote or published this list, when that is known. Points at an
    /// author row.
    #[serde(default)]
    pub author_id: Option<String>,
    /// A link to the upstream source of an external glossary.
    #[serde(default)]
    pub source_url: Option<String>,
    /// The publisher named on an external source.
    #[serde(default)]
    pub source_publisher: Option<String>,
    /// A citation or other reference for the source of an external glossary.
    #[serde(default)]
    pub source_reference: Option<String>,
}

fn default_origin() -> String {
    ORIGIN_INTERNAL.to_string()
}

/// A person, organization, or standards body that authors a glossary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub id: String,
    pub name: String,
    /// `person`, `organization`, or `standards-body`.
    pub author_type: String,
    /// A home page or contact address when one is known.
    #[serde(default)]
    pub url: Option<String>,
    /// A short note about the author. May be empty.
    #[serde(default)]
    pub notes: String,
}

/// One term that a search found, with the list that holds it. A search looks
/// in every list that is not archived.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    pub term: Term,
    /// The name of the list that holds the term.
    pub knowledge_based_system_name: String,
    /// The type of the list that holds the term.
    #[serde(rename = "type")]
    pub system_type: String,
    /// Where the text was found: `word`, `alt_label` or `definition`. When
    /// the text is in more than one place, this is the first of those three.
    pub matched_in: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    pub id: String,
    pub system_id: String,
    pub word: String,
    pub definition: String,
    pub lifecycle_status_id: String,
    /// The fixed id of this term inside a SKOS list. The address
    /// of the term is the namespace of its list plus this. A term on a terms
    /// list has none. Versions written before this field existed read back
    /// with none too.
    #[serde(default)]
    pub concept_id: Option<String>,
    /// A short code for the term, such as `quickbooks.account`. Starts as the
    /// prefix, a dot, and the concept id.
    #[serde(default)]
    pub notation: Option<String>,
    /// Other names people use for the same term.
    #[serde(default)]
    pub alt_labels: Vec<String>,
    /// The term this one sits below in the tree, if it has one. The parent is
    /// a term in the same list. A term read through a taxonomy shows the
    /// parent it has in that taxonomy. A term in a glossary has none.
    #[serde(default)]
    pub parent_id: Option<String>,
}

/// What a caller sends to add a term. Only the word and the definition are
/// needed. The last three exist only on a SKOS list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewTerm {
    pub word: String,
    pub definition: String,
    #[serde(default)]
    pub lifecycle_status_id: Option<String>,
    /// Left out, Conexus makes one from the word.
    #[serde(default)]
    pub concept_id: Option<String>,
    /// Left out, it starts as the prefix, a dot, and the concept id.
    #[serde(default)]
    pub notation: Option<String>,
    #[serde(default)]
    pub alt_labels: Option<Vec<String>>,
    /// The term to put this one below. Left out, the term has no parent.
    #[serde(default)]
    pub parent_id: Option<String>,
}

/// What a caller sends to change a term. Only the fields that are sent change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TermPatch {
    #[serde(default)]
    pub word: Option<String>,
    #[serde(default)]
    pub definition: Option<String>,
    #[serde(default)]
    pub lifecycle_status_id: Option<String>,
    /// The concept id of a term is fixed. Sending the one it has is accepted,
    /// and sending a different one is refused.
    #[serde(default)]
    pub concept_id: Option<String>,
    /// Blank takes the notation off the term.
    #[serde(default)]
    pub notation: Option<String>,
    /// The whole list of other names. It replaces the list that was there.
    #[serde(default)]
    pub alt_labels: Option<Vec<String>>,
    /// The term to put this one below. Blank takes the parent off the term.
    #[serde(default)]
    pub parent_id: Option<String>,
}

/// What a caller sends to promote a glossary to a SKOS list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionRequest {
    pub namespace: String,
    pub prefix: String,
    /// A concept id to use for a term in place of the one made from its word.
    /// The key is the id of the term.
    #[serde(default)]
    pub concept_ids: std::collections::BTreeMap<String, String>,
}

/// One term as it will be after promotion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposedConcept {
    pub item_id: String,
    pub word: String,
    pub concept_id: String,
    pub notation: String,
    /// The full address of the term: the namespace plus the concept id.
    pub uri: String,
}

/// One thing that stops a promotion. `kind` is a fixed word a program can
/// test, `message` is the sentence a person reads, and `item_ids` names every
/// term that is part of the problem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionProblem {
    pub kind: String,
    pub message: String,
    #[serde(default)]
    pub item_ids: Vec<String>,
    #[serde(default)]
    pub words: Vec<String>,
}

pub const PROBLEM_NAMESPACE: &str = "bad_namespace";
pub const PROBLEM_PREFIX: &str = "bad_prefix";
pub const PROBLEM_CONCEPT_ID: &str = "bad_concept_id";
pub const PROBLEM_SAME_CONCEPT_ID: &str = "same_concept_id";
pub const PROBLEM_SAME_WORD: &str = "same_word";
pub const PROBLEM_UNKNOWN_ITEM: &str = "unknown_item";

/// What a promotion would do. A dry run returns this and changes nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionPreview {
    pub system_id: String,
    pub to: String,
    pub namespace: String,
    pub prefix: String,
    pub concepts: Vec<ProposedConcept>,
    pub problems: Vec<PromotionProblem>,
    /// True when there are no problems, so the promotion can go ahead.
    pub can_promote: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionRow {
    pub id: String,
    pub object_id: String,
    pub object_type: String,
    pub version_number: i64,
    pub changed_at: String,
    pub state_json: String,
    pub user_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestData {
    pub system_id: String,
    pub car_id: String,
    pub engine_id: String,
    pub tire_id: String,
}

/// One dictionary entry stored for a glossary, with its connector and an
/// optional link to the term that was made from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredDictionaryEntry {
    pub id: String,
    pub system_id: String,
    pub connector_id: String,
    pub entry: crate::dictionary::DictionaryEntry,
    /// The glossary term made or updated from this entry, when one exists.
    #[serde(default)]
    pub term_id: Option<String>,
}
