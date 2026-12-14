//! Claude Code login / logout argv and hints.

use std::path::Path;
use std::time::Duration;

/// How long to wait for a login URL on stdout/stderr before giving up.
pub(super) const URL_WAIT: Duration = Duration::from_secs(15);

/// argv for `claude auth login --claudeai`.
pub(super) fn login_args() -> &'static [&'static str] {
    &["auth", "login", "--claudeai"]
}

/// argv for `claude auth logout`.
pub(super) fn logout_args() -> &'static [&'static str] {
    &["auth", "logout"]
}

/// Message when no URL appears without a TTY. Safe to show in the UI.
pub(super) fn no_url_message(binary: &Path) -> String {
    format!(
        "Claude login did not print a browser URL. Run `{} auth login` in a terminal to sign in.",
        binary.display()
    )
}
