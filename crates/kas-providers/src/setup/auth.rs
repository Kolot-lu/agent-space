//! Auth-status argv and parsing, shared with the profile login probes.

use crate::profiles::{parse_claude_auth, parse_cursor_auth};
use kas_app::AccountLabel;
use kas_domain::ProviderId;

/// Parsed subscription login. Callers must not log the email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedAuth {
    /// Whether the CLI reports a logged-in subscription.
    pub logged_in: bool,
    /// Account label, when the CLI included one.
    pub account: Option<AccountLabel>,
}

pub(crate) fn status_args(provider: &ProviderId) -> &'static [&'static str] {
    match provider.as_str() {
        "cursor" => &["status", "--format", "json"],
        _ => &["auth", "status"],
    }
}

pub(crate) fn status_fix_command(provider: &ProviderId) -> Option<String> {
    match provider.as_str() {
        "cursor" => Some("cursor-agent status --format json".to_owned()),
        "claude" => Some("claude auth status".to_owned()),
        _ => None,
    }
}

pub(crate) fn parse_provider_auth(provider: &ProviderId, text: &str) -> Option<ParsedAuth> {
    match provider.as_str() {
        "cursor" => parse_cursor_auth(text).map(|auth| ParsedAuth {
            logged_in: auth.logged_in,
            account: label(auth.email, None),
        }),
        "claude" => parse_claude_auth(text).map(|auth| ParsedAuth {
            logged_in: auth.logged_in,
            account: label(auth.email, auth.plan),
        }),
        _ => None,
    }
}

fn label(email: Option<String>, plan: Option<String>) -> Option<AccountLabel> {
    if email.is_none() && plan.is_none() {
        None
    } else {
        Some(AccountLabel { email, plan })
    }
}
