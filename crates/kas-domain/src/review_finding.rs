//! One finding from a reviewer and the model suggestion for the reviewer.

use crate::{DomainError, ModelChoice, ProviderId};
use serde::{Deserialize, Serialize};

const FINDING_TEXT_MAX: usize = 1000;
const FILE_MAX: usize = 300;

/// Severity of one review finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverity {
    /// Blocks merge.
    Blocker,
    /// Serious issue.
    Major,
    /// Smaller issue.
    Minor,
    /// Style note.
    Nit,
}

/// One finding from a reviewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewFinding {
    severity: FindingSeverity,
    file: Option<String>,
    line: Option<u32>,
    text: String,
}

impl ReviewFinding {
    /// Builds a finding after validating text and optional file length.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when text is empty or over the limit, or `file` is too long.
    pub fn new(
        severity: FindingSeverity,
        file: Option<String>,
        line: Option<u32>,
        text: &str,
    ) -> Result<Self, DomainError> {
        let text = text.trim().to_owned();
        match text.chars().count() {
            0 => {
                return Err(DomainError::Invalid {
                    field: "finding_text",
                    reason: "must not be empty",
                });
            }
            len if len > FINDING_TEXT_MAX => {
                return Err(DomainError::Invalid {
                    field: "finding_text",
                    reason: "must be at most 1000 characters",
                });
            }
            _ => {}
        }
        let file = match file {
            Some(path) => {
                let path = path.trim().to_owned();
                if path.chars().count() > FILE_MAX {
                    return Err(DomainError::Invalid {
                        field: "finding_file",
                        reason: "must be at most 300 characters",
                    });
                }
                if path.is_empty() { None } else { Some(path) }
            }
            None => None,
        };
        Ok(Self {
            severity,
            file,
            line,
            text,
        })
    }

    /// Finding severity.
    #[must_use]
    pub const fn severity(&self) -> FindingSeverity {
        self.severity
    }

    /// Optional file path.
    #[must_use]
    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }

    /// Optional line number.
    #[must_use]
    pub const fn line(&self) -> Option<u32> {
        self.line
    }

    /// Finding text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// First available choice whose provider differs from `author`; otherwise the first choice.
#[must_use]
pub fn suggest_reviewer(author: &ProviderId, available: &[ModelChoice]) -> Option<ModelChoice> {
    available
        .iter()
        .find(|choice| choice.provider != *author)
        .cloned()
        .or_else(|| available.first().cloned())
}
