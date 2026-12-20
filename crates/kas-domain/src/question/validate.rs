//! Length checks for question text, context, answers and notes.

use crate::DomainError;

pub(super) const TEXT_MAX_CHARS: usize = 2000;
pub(super) const CONTEXT_MAX_CHARS: usize = 4000;
pub(super) const ANSWER_MAX_CHARS: usize = 4000;
pub(super) const NOTE_MAX_CHARS: usize = 500;

pub(super) fn normalize_required(
    value: String,
    field: &'static str,
    max: usize,
) -> Result<String, DomainError> {
    let trimmed = value.trim();
    let len = trimmed.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field,
            reason: "must not be empty",
        });
    }
    if len > max {
        return Err(DomainError::Invalid {
            field,
            reason: "too long",
        });
    }
    if trimmed.len() == value.len() {
        Ok(value)
    } else {
        Ok(trimmed.to_owned())
    }
}

pub(super) fn normalize_optional(
    value: Option<String>,
    field: &'static str,
    max: usize,
) -> Result<Option<String>, DomainError> {
    match value {
        None => Ok(None),
        Some(text) => Ok(Some(normalize_required(text, field, max)?)),
    }
}

/// Escalation notes may be empty; only the 500-character cap applies.
pub(super) fn normalize_note(value: Option<String>) -> Result<Option<String>, DomainError> {
    let Some(text) = value else {
        return Ok(None);
    };
    let trimmed = text.trim();
    if trimmed.chars().count() > NOTE_MAX_CHARS {
        return Err(DomainError::Invalid {
            field: "note",
            reason: "too long",
        });
    }
    if trimmed.is_empty() {
        Ok(None)
    } else if trimmed.len() == text.len() {
        Ok(Some(text))
    } else {
        Ok(Some(trimmed.to_owned()))
    }
}
