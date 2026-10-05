use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConexusError {
    #[error("not found")]
    NotFound,
    #[error("this system is not a terms list")]
    NotTermsList,
    #[error("word already exists in this system")]
    DuplicateWord,
    #[error("this system is not a concept scheme")]
    NotConceptScheme,
    #[error("another concept in this scheme already has that preferred label")]
    DuplicateLabel,
    #[error("an alternative label cannot be the same as the preferred label")]
    LabelClash,
    #[error("a concept cannot sit under itself or under a concept below it")]
    Loop,
    #[error("that would put a concept below the last level of this scheme")]
    TooDeep,
    #[error("this concept has concepts under it. Move or delete those first")]
    HasNarrower,
    #[error("{0} can hold at most {1}")]
    TooMany(&'static str, usize),
    #[error("{0} is not usable: {1}")]
    Invalid(&'static str, &'static str),
    #[error("{0} cannot be empty")]
    Blank(&'static str),
    #[error("{0} is longer than {1} characters")]
    TooLong(&'static str, usize),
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
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ConexusError>;
