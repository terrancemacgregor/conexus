use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConexusError {
    #[error("not found")]
    NotFound,
    #[error("this system is not a terms list")]
    NotTermsList,
    #[error("word already exists in this system")]
    DuplicateWord,
    #[error("unknown object type")]
    UnknownObjectType,
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ConexusError>;
