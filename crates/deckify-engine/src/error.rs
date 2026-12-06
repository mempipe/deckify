use serde::Serialize;

use crate::deck::NodeId;

/// Why a package could not be opened. Opening fails only when the engine
/// cannot model the presentation safely.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("not a readable ZIP package: {0}")]
    Zip(String),
    #[error("package is missing {0}")]
    MissingPart(String),
    #[error("package relationships name no main document")]
    NoMainDocument,
    #[error("main document part {0} is missing from the package")]
    MissingMainPart(String),
    #[error("main document has content type {0:?}, not PresentationML")]
    NotPresentation(Option<String>),
    #[error("{part}: XML is not well-formed: {message}")]
    Xml { part: String, message: String },
    #[error("{part}: unsupported: {reason}")]
    Unsupported { part: String, reason: String },
}

/// Why a command was refused. A refusal changes nothing.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum EditError {
    #[error("no node {node} in the deck as it reads now")]
    UnknownNode { node: NodeId },
    #[error("{node} is not {expected}")]
    WrongKind {
        node: NodeId,
        expected: &'static str,
    },
    #[error("{node} cannot be changed: {reason}")]
    ReadOnly { node: NodeId, reason: String },
    #[error("range {start}..{end} is outside {node}, which has {len} characters")]
    Range {
        node: NodeId,
        start: usize,
        end: usize,
        len: usize,
    },
    #[error("text cannot contain {found:?}: {reason}")]
    InvalidText { found: char, reason: &'static str },
    #[error("{node}: {reason}")]
    Refused { node: NodeId, reason: String },
}

/// A refused batch: which command, counted from zero, and why.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[error("command {command} was refused: {error}")]
pub struct Refusal {
    pub command: usize,
    #[serde(flatten)]
    pub error: EditError,
}

/// The shared state holds something no command writes. Reading never guesses
/// around it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the shared state is damaged at {key}: {reason}")]
pub struct Corrupt {
    pub key: String,
    pub reason: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("could not write the package: {0}")]
    Zip(String),
    #[error(transparent)]
    Read(#[from] OpenError),
    #[error(transparent)]
    Corrupt(#[from] Corrupt),
}

impl From<zip::result::ZipError> for ExportError {
    fn from(e: zip::result::ZipError) -> Self {
        ExportError::Zip(e.to_string())
    }
}

impl From<std::io::Error> for ExportError {
    fn from(e: std::io::Error) -> Self {
        ExportError::Zip(e.to_string())
    }
}

/// Why a batch could not be prepared.
#[derive(Debug, thiserror::Error)]
pub enum PrepareError {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    Corrupt(#[from] Corrupt),
}
