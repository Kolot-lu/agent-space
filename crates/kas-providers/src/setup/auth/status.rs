//! Auth-status argv and parsing, shared with the profile login probes.

use crate::profiles::setup_spec_for;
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
    match setup_spec_for(provider.as_str()) {
        Some(spec) => spec.status_argv,
        None => &["auth", "status"],
    }
}

pub(crate) fn status_fix_command(provider: &ProviderId) -> Option<String> {
    setup_spec_for(provider.as_str()).map(|spec| spec.status_fix_label.to_owned())
}

pub(crate) fn parse_provider_auth(provider: &ProviderId, text: &str) -> Option<ParsedAuth> {
    let spec = setup_spec_for(provider.as_str())?;
    let parsed = (spec.auth_parse)(text)?;
    Some(ParsedAuth {
        logged_in: parsed.logged_in,
        account: label(parsed.email, parsed.plan),
    })
}

fn label(email: Option<String>, plan: Option<String>) -> Option<AccountLabel> {
    if email.is_none() && plan.is_none() {
        None
    } else {
        Some(AccountLabel { email, plan })
    }
}
