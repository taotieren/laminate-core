use thiserror::Error;

#[derive(Debug, Error)]
pub enum EdaError {
    #[error("unsupported operation: {0}")]
    Unsupported(String),
    #[error("invalid command: {0}")]
    InvalidCommand(String),
    #[error("backend error: {0}")]
    Backend(String),
}
