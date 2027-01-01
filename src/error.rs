use thiserror::Error;

use crate::models::PromotionPreview;

/// The problems of a blocked promotion, as one line.
fn blocked_summary(preview: &PromotionPreview) -> String {
    preview
        .problems
        .iter()
        .map(|problem| problem.message.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Error)]
pub enum ConexusError {
    #[error("not found")]
    NotFound,
    #[error("this system does not hold terms")]
    NotGlossary,
    /// Something only a SKOS list can do was asked of a list that
    /// has not been promoted.
    #[error("this list is not a SKOS list. Promote it first")]
    NotSkos,
    /// Promotion only goes up, and only once.
    #[error("this list is already a SKOS list")]
    AlreadyPromoted,
    /// A promotion that still has problems. The preview inside names each one.
    #[error("the promotion is blocked: {}", blocked_summary(.0))]
    PromotionBlocked(Box<PromotionPreview>),
    /// A concept id is in use, or was used by a term that is now deleted. A
    /// concept id is never given to a second term.
    #[error("the concept id {0} is in use, or was used before. A concept id is never used twice")]
    ConceptIdTaken(String),
    /// The concept id of a term is fixed once it is set.
    #[error("a concept id cannot change after it is set")]
    ConceptIdFixed,
    /// Another name for a term that is already the word of a term, or already
    /// another name of a term, in the same list.
    #[error("{0} cannot be both a word and another name in this list")]
    LabelTaken(String),
    #[error("word already exists in this system")]
    DuplicateWord,
    #[error("{0} cannot be empty")]
    Blank(&'static str),
    #[error("{0} is longer than {1} characters")]
    TooLong(&'static str, usize),
    #[error("{0}: no more than {1} are allowed")]
    TooMany(&'static str, usize),
    /// A field that is filled in, and short enough, but not in the right form.
    #[error("{0}: {1}")]
    Invalid(&'static str, String),
    #[error("unknown object type")]
    UnknownObjectType,
    /// No model is set up on this machine, so nothing can be asked to read a
    /// document. The editor turns this into a link to the setup page.
    #[error("no model is set up on this machine")]
    NoProvider,
    /// The model service was reached and said no, or said something this
    /// program could not read. The words come from the service.
    #[error("the model service failed: {0}")]
    Provider(String),
    /// An external dictionary source was reached and failed, or said
    /// something this program could not read.
    #[error("the dictionary source failed: {0}")]
    DictionarySource(String),
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ConexusError>;
