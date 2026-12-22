use std::fmt;

/// Unified error type for the headless engine.
#[derive(Debug)]
pub enum EngineError {
    Io(std::io::Error),
    Library(String),
    Metadata(String),
    Lyrics(String),
    Decode(String),
    Audio(String),
    Json(serde_json::Error),
}

pub type Result<T> = std::result::Result<T, EngineError>;

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::Library(message) => write!(f, "Library error: {message}"),
            Self::Metadata(message) => write!(f, "Metadata error: {message}"),
            Self::Lyrics(message) => write!(f, "Lyrics error: {message}"),
            Self::Decode(message) => write!(f, "Decode error: {message}"),
            Self::Audio(message) => write!(f, "Audio output error: {message}"),
            Self::Json(error) => write!(f, "JSON error: {error}"),
        }
    }
}

impl std::error::Error for EngineError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for EngineError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for EngineError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}
