//! Validated merge-check command for a repository.

use crate::DomainError;
use serde::{Deserialize, Serialize};

/// Maximum merge checks stored on one repository.
pub const MAX_MERGE_CHECKS: usize = 10;

const NAME_MAX: usize = 40;
const ARGV_MAX: usize = 32;

/// One command the merge queue runs on a candidate commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeCheck {
    name: String,
    argv: Vec<String>,
}

impl MergeCheck {
    /// Builds a check after validating `name` and `argv`.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the name is empty or longer than 40
    /// characters, or `argv` is empty, longer than 32 items, or contains an empty item.
    pub fn new(name: String, argv: Vec<String>) -> Result<Self, DomainError> {
        let name = take_name(name)?;
        let argv = take_argv(argv)?;
        Ok(Self { name, argv })
    }

    /// Display name of the check.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Argument vector including the program.
    #[must_use]
    pub fn argv(&self) -> &[String] {
        &self.argv
    }
}

/// Validates a repository's check list: count and unique names.
///
/// # Errors
/// Returns [`DomainError::Invalid`] when there are more than [`MAX_MERGE_CHECKS`]
/// items or two checks share a name.
pub(crate) fn validate_merge_checks(checks: &[MergeCheck]) -> Result<(), DomainError> {
    if checks.len() > MAX_MERGE_CHECKS {
        return Err(DomainError::Invalid {
            field: "merge_checks",
            reason: "too many",
        });
    }
    let mut names = Vec::with_capacity(checks.len());
    for check in checks {
        if names.iter().any(|name| *name == check.name()) {
            return Err(DomainError::Invalid {
                field: "merge_checks",
                reason: "duplicate name",
            });
        }
        names.push(check.name());
    }
    Ok(())
}

fn take_name(name: String) -> Result<String, DomainError> {
    let trimmed = name.trim();
    let len = trimmed.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field: "name",
            reason: "must not be empty",
        });
    }
    if len > NAME_MAX {
        return Err(DomainError::Invalid {
            field: "name",
            reason: "too long",
        });
    }
    if trimmed.len() == name.len() {
        Ok(name)
    } else {
        Ok(trimmed.to_owned())
    }
}

fn take_argv(argv: Vec<String>) -> Result<Vec<String>, DomainError> {
    if argv.is_empty() {
        return Err(DomainError::Invalid {
            field: "argv",
            reason: "must not be empty",
        });
    }
    if argv.len() > ARGV_MAX {
        return Err(DomainError::Invalid {
            field: "argv",
            reason: "too many",
        });
    }
    if argv.iter().any(String::is_empty) {
        return Err(DomainError::Invalid {
            field: "argv",
            reason: "items must not be empty",
        });
    }
    Ok(argv)
}
