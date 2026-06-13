//! Error type for the verification layer.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TouchstoneError {
    #[error("no verifiers registered in the pipeline")]
    NoVerifiers,

    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("invalid request: {0}")]
    InvalidRequest(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, TouchstoneError>;
