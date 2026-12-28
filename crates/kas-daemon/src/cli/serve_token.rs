//! The UI token of `kas serve`.

use super::panic_cmd::UI_TOKEN_FILE;
use kas_remote::{ConnectError, load_or_create_token};
use std::path::Path;

/// The token given by flag or env, else the one in `{data_dir}/ui.token`, created on first start.
///
/// The file lets `kas pair`, `kas stop`, `kas panic` and `kas update` reach a daemon that a service
/// started. The token itself is never printed: a service would keep it in the system log.
///
/// # Errors
/// Fails when the token file cannot be read, written or made private.
pub fn serve_token(given: Option<String>, data_dir: &Path) -> Result<String, ConnectError> {
    match given {
        Some(token) => Ok(token),
        None => load_or_create_token(data_dir, UI_TOKEN_FILE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::panic_cmd::resolve_token;

    #[test]
    fn a_daemon_without_a_token_can_be_reached_by_the_other_commands() {
        let dir = tempfile::tempdir().expect("dir");
        let token = serve_token(None, dir.path()).expect("first start");
        assert_eq!(resolve_token(None, None, dir.path()), Ok(token.clone()));
        assert_eq!(serve_token(None, dir.path()).expect("restart"), token);
    }

    #[test]
    fn a_given_token_is_used_and_not_stored() {
        let dir = tempfile::tempdir().expect("dir");
        let token = serve_token(Some("given".into()), dir.path()).expect("token");
        assert_eq!(token, "given");
        assert!(!dir.path().join(UI_TOKEN_FILE).exists());
    }
}
