//! Absolute-path and email scrubbing for fixture text.

/// Placeholder email allowed in committed fixtures.
pub(crate) const ALLOWED_EMAIL: &str = "user@example.com";

const TOY_REPO_PATH: &str = "/home/user/repo";
const TOY_REPO_ENCODED: &str = "-home-user-toy-repo";

/// Absolute path prefixes that must not appear outside `/home/user/…`.
pub(crate) const FORBIDDEN_HOME_PREFIXES: &[&str] = &[
    "/Users/",
    "/private/",
    "/var/folders",
    "C:\\Users",
    "C:/Users",
];

/// Path scrubbing (idempotent). Does not encode a deny-list of personal plugin names.
pub(crate) fn sanitize_text(input: &str) -> String {
    let mut text = input.to_owned();
    // Collapse the recorded toy-repo cwd (split so source has no hyphenated spike token).
    // Repo folder name matches the GitHub repository (`Kolot-lu/agent-space`), not the product.
    let toy_cwd = format!(
        "/home/user/{}/s2-acp/toy-repo",
        concat!("agent", "-space", "/spikes")
    );
    text = text.replace(&toy_cwd, TOY_REPO_PATH);
    let toy_encoded = format!(
        "-home-user-{}-s2-acp-toy-repo",
        concat!("agent", "-space", "-spikes")
    );
    text = text.replace(&toy_encoded, TOY_REPO_ENCODED);
    scrub_forbidden_home_prefixes(&text)
}

/// Asserts fixture text has no host home prefixes and only the placeholder email.
pub(crate) fn assert_text_paths_and_emails(path: &std::path::Path, text: &str) {
    for prefix in FORBIDDEN_HOME_PREFIXES {
        assert!(
            !text.contains(prefix),
            "{} contains forbidden path prefix {:?}",
            path.display(),
            prefix
        );
    }
    for email in find_emails(text) {
        assert_eq!(
            email,
            ALLOWED_EMAIL,
            "{} contains non-placeholder email {:?}",
            path.display(),
            email
        );
    }
}

fn scrub_forbidden_home_prefixes(text: &str) -> String {
    let mut result = text.to_owned();
    for prefix in FORBIDDEN_HOME_PREFIXES {
        while let Some(start) = result.find(prefix) {
            let after_prefix = start + prefix.len();
            let rest = &result[after_prefix..];
            let user_len = rest
                .find(|c: char| c == '/' || c == '\\' || c == '"' || c.is_whitespace())
                .unwrap_or(rest.len());
            let end = after_prefix + user_len;
            result.replace_range(start..end, "/home/user");
        }
    }
    result
}

fn find_emails(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'@' {
            i += 1;
            continue;
        }
        let left = email_local_start(bytes, i);
        let right = email_domain_end(bytes, i + 1);
        if left < i && right > i + 1 {
            let candidate = &text[left..right];
            if candidate.contains('.') && !candidate.starts_with('.') && !candidate.ends_with('.') {
                out.push(candidate);
            }
        }
        i += 1;
    }
    out
}

fn email_local_start(bytes: &[u8], at: usize) -> usize {
    let mut j = at;
    while j > 0 {
        let c = bytes[j - 1];
        if c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'%' | b'+' | b'-') {
            j -= 1;
        } else {
            break;
        }
    }
    j
}

fn email_domain_end(bytes: &[u8], start: usize) -> usize {
    let mut j = start;
    while j < bytes.len() {
        let c = bytes[j];
        if c.is_ascii_alphanumeric() || c == b'.' || c == b'-' {
            j += 1;
        } else {
            break;
        }
    }
    j
}
