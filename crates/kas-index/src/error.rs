//! Indexer failures mapped to [`kas_app::AppError::Runtime`] at the port boundary.

use kas_app::AppError;
use std::io;
use thiserror::Error;

/// Failures while loading a grammar, compiling a query, or scanning a repository.
#[derive(Debug, Error)]
pub enum IndexError {
    /// The tree-sitter language could not be assigned to a parser.
    #[error("failed to load {language} grammar: {message}")]
    Grammar {
        /// Language label (`rust`, `typescript`, …).
        language: &'static str,
        /// Underlying parser message.
        message: String,
    },
    /// A language query file failed to compile.
    #[error("failed to compile {language} query: {message}")]
    Query {
        /// Language label (`rust`, `typescript`, …).
        language: &'static str,
        /// Underlying query compiler message.
        message: String,
    },
    /// The scan root is missing or is not a directory.
    #[error("repository root is not a directory: {path}")]
    NotDirectory {
        /// Path that was passed to the detector.
        path: String,
    },
    /// A filesystem read failed while scanning.
    #[error("failed to read {path}: {source}")]
    Io {
        /// Path that could not be read.
        path: String,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },
}

impl From<IndexError> for AppError {
    fn from(value: IndexError) -> Self {
        Self::Runtime(value.to_string())
    }
}

impl IndexError {
    pub(crate) fn io(path: &std::path::Path, source: io::Error) -> Self {
        Self::Io {
            path: path.display().to_string(),
            source,
        }
    }
}
