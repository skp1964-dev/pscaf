//! Error type shared by the host and the stack plugins.

use std::fmt;

/// A host or stack failure, reported by the CLI as `Error: <message>`.
#[derive(Debug)]
pub struct Error(String);

impl Error {
    /// Build an error from any displayable message.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

/// Result type used across pscaf.
pub type Result<T> = std::result::Result<T, Error>;
