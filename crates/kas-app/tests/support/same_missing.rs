//! Shared assertion: a foreign id must look exactly like a missing id.

use kas_app::AppError;

pub(crate) fn assert_same_missing(
    foreign: &AppError,
    missing: &AppError,
    foreign_id: &str,
    missing_id: &str,
) {
    assert!(matches!(foreign, AppError::NotFound { .. }), "{foreign:?}");
    assert_eq!(
        foreign.to_string().replace(foreign_id, "id"),
        missing.to_string().replace(missing_id, "id"),
    );
}
