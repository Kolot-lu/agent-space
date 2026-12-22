//! Local UI socket token checks.

/// Returns whether `provided` matches the configured UI `expected` token, in constant time for
/// equal lengths.
#[must_use]
pub(crate) fn token_matches(expected: &str, provided: &str) -> bool {
    kas_domain::ct_eq(expected.as_bytes(), provided.as_bytes())
}
