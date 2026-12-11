use thiserror::Error;

#[derive(Debug, Error)]
pub enum EdaError {
    #[error("unsupported operation: {0}")]
    Unsupported(String),
    #[error("invalid command: {0}")]
    InvalidCommand(String),
    #[error("invalid parameter: {0}")]
    InvalidParameter(String),
    #[error("backend error: {0}")]
    Backend(String),
    #[error("empty name: {0}")]
    EmptyName(&'static str),
    #[error("duplicate document: {0}")]
    DuplicateDocument(String),
    #[error("duplicate component: {0}")]
    DuplicateComponent(String),
    #[error("duplicate reference: {0}")]
    DuplicateReference(String),
    #[error("duplicate net: {0}")]
    DuplicateNet(String),
    #[error("unknown document: {0}")]
    UnknownDocument(String),
    #[error("unknown component: {0}")]
    UnknownComponent(String),
    #[error("unknown net: {0}")]
    UnknownNet(String),
    #[error("pin {pin} already belongs to net {net}")]
    PinAlreadyConnected { pin: String, net: String },
}
