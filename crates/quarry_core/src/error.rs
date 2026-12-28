use std::path::Path;

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

/// What went wrong, with a sentence that can be shown to the user.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    File(String),
    #[error("The library database reported a problem: {0}")]
    Database(#[from] rusqlite::Error),
}

impl Error {
    pub fn file(doing: &str, path: &Path, error: impl std::fmt::Display) -> Self {
        Self::File(format!("Could not {doing} {}: {error}", path.display()))
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid",
            Self::NotFound(_) => "notFound",
            Self::File(_) => "file",
            Self::Database(_) => "database",
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("Error", 2)?;
        out.serialize_field("kind", self.kind())?;
        out.serialize_field("message", &self.to_string())?;
        out.end()
    }
}
