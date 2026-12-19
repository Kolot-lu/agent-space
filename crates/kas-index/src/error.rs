//! Indexer failures mapped to [`kas_app::AppError::Runtime`] at the port boundary.

use kas_app::AppError;
use thiserror::Error;

/// Failures while loading a grammar or compiling a query.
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
}

impl From<IndexError> for AppError {
    fn from(value: IndexError) -> Self {
        Self::Runtime(value.to_string())
    }
}
