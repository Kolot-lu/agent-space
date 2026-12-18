//! Shared [`AppError::NotFound`] helpers for service loaders.

use crate::AppError;
use crate::AppResult;

/// Converts a missing optional into [`AppError::NotFound`].
pub(crate) fn not_found<T>(entity: &'static str, id: String, value: Option<T>) -> AppResult<T> {
    value.ok_or(AppError::NotFound { entity, id })
}
