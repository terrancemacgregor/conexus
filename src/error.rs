use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConexusError {
    #[error("not found")]
    NotFound,
    #[error("this system is not a terms list")]
    NotTermsList,
    #[error("word already exists in this system")]
    DuplicateWord,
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
