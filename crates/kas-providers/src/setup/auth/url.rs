//! Login URL extraction and per-provider host allowlists.

use crate::profiles::setup_spec_for;
use kas_domain::ProviderId;
use url::{Host, Url};

/// Extracts the first `https://` URL from a CLI output line.
///
/// Stops at whitespace or common trailing punctuation. Never returns `http://`.
#[must_use]
pub fn extract_https_url(line: &str) -> Option<String> {
    let start = line.find("https://")?;
    let rest = &line[start..];
    let end = rest
        .find(|ch: char| ch.is_whitespace() || matches!(ch, ')' | ']' | '"' | '\'' | ',' | ';'))
        .unwrap_or(rest.len());
    let candidate = rest[..end].trim_end_matches(['.', '>', '<']);
    if candidate.len() <= "https://".len() {
        return None;
    }
    Some(candidate.to_owned())
}

/// Whether `url` is an allowed https login address for `provider`.
///
/// Parsed with the `url` crate (WHATWG). Rejects credentials, non-443 ports, IP hosts,
/// trailing-dot domains, and lookalike hosts.
#[must_use]
pub fn allows_sign_in_url(provider: &ProviderId, url: &str) -> bool {
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    if parsed.port_or_known_default() != Some(443) {
        return false;
    }
    let Some(Host::Domain(domain)) = parsed.host() else {
        return false;
    };
    if domain.ends_with('.') {
        return false;
    }
    let domain = domain.to_ascii_lowercase();
    let Some(spec) = setup_spec_for(provider.as_str()) else {
        return false;
    };
    if host_matches(&domain, spec.sign_in_hosts) {
        return true;
    }
    spec.sign_in_subdomains
        .iter()
        .any(|apex| host_is_subdomain(&domain, apex))
}

fn host_matches(host: &str, allowed: &[&str]) -> bool {
    allowed.contains(&host)
}

fn host_is_subdomain(host: &str, apex: &str) -> bool {
    host.len() > apex.len() + 1
        && host.ends_with(apex)
        && host.as_bytes().get(host.len() - apex.len() - 1) == Some(&b'.')
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{allows_sign_in_url, extract_https_url};
    use kas_domain::ProviderId;

    fn provider(id: &str) -> ProviderId {
        ProviderId::new(id).expect("id")
    }

    #[test]
    fn extracts_first_https_url() {
        let line = "Open https://claude.ai/oauth/authorize?code=PLACEHOLDER then continue";
        assert_eq!(
            extract_https_url(line).as_deref(),
            Some("https://claude.ai/oauth/authorize?code=PLACEHOLDER")
        );
    }

    #[test]
    fn rejects_http_lookalikes_and_bypass_tricks() {
        let claude = provider("claude");
        assert!(!allows_sign_in_url(
            &claude,
            "http://claude.ai/oauth/authorize"
        ));
        assert!(!allows_sign_in_url(
            &claude,
            "https://claude.ai.evil.com/phish"
        ));
        assert!(!allows_sign_in_url(&claude, "https://evil.com/claude.ai"));
        assert!(!allows_sign_in_url(
            &claude,
            r"https://evil.com\@claude.ai/x"
        ));
        assert!(!allows_sign_in_url(&claude, "https://claude.ai@evil.com/x"));
        assert!(!allows_sign_in_url(
            &claude,
            "https://user:pw@claude.ai/oauth"
        ));
        assert!(!allows_sign_in_url(&claude, "https://127.0.0.1/oauth"));
        assert!(!allows_sign_in_url(&claude, "https://[::1]/oauth"));
        assert!(!allows_sign_in_url(&claude, "https://claude.ai:8443/oauth"));
        assert!(!allows_sign_in_url(&claude, "https://claude.ai./oauth"));
        assert!(allows_sign_in_url(
            &claude,
            "https://claude.ai/oauth/authorize"
        ));
        assert!(allows_sign_in_url(
            &claude,
            "https://CLAUDE.AI/oauth/authorize"
        ));
        assert!(allows_sign_in_url(
            &claude,
            "https://console.anthropic.com/login"
        ));
        assert!(allows_sign_in_url(
            &claude,
            "https://api.anthropic.com/login"
        ));
        let cursor = provider("cursor");
        assert!(allows_sign_in_url(
            &cursor,
            "https://cursor.com/loginDeepControl"
        ));
        assert!(allows_sign_in_url(
            &cursor,
            "https://authenticator.cursor.com/login"
        ));
        assert!(!allows_sign_in_url(
            &cursor,
            "https://cursor.com.evil.com/x"
        ));
        let opencode = provider("opencode");
        assert!(allows_sign_in_url(&opencode, "https://opencode.ai/auth"));
        assert!(allows_sign_in_url(
            &opencode,
            "https://auth.opencode.ai/login"
        ));
        assert!(!allows_sign_in_url(
            &opencode,
            "https://opencode.ai.evil.com/x"
        ));
    }
}
