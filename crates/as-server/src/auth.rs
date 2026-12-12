//! Local UI socket token checks.

/// Returns whether `provided` matches the configured UI `expected` token.
///
/// Uses plain string equality. Constant-time compare is not required for the local
/// loopback UI token (see ARCHITECTURE §12); revisit if the socket is ever exposed remotely.
#[must_use]
pub(crate) fn token_matches(expected: &str, provided: &str) -> bool {
    expected == provided
}
