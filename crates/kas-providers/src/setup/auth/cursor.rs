//! Cursor Agent login / logout argv and environment.

use std::time::Duration;

/// How long to wait for a login URL when `NO_OPEN_BROWSER=1`.
pub(super) const URL_WAIT: Duration = Duration::from_secs(15);

/// argv for `cursor-agent login`.
pub(super) fn login_args() -> &'static [&'static str] {
    &["login"]
}

/// argv for `cursor-agent logout`.
pub(super) fn logout_args() -> &'static [&'static str] {
    &["logout"]
}

/// Env that asks the CLI to print the URL instead of opening a browser.
pub(super) fn login_env() -> &'static [(&'static str, &'static str)] {
    &[("NO_OPEN_BROWSER", "1")]
}
