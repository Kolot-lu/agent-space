//! Parse git config remotes and strip URL userinfo.

/// Extracts `(name, url)` remotes from a git config file.
pub(super) fn parse_remotes(config: &str) -> Vec<(String, String)> {
    let mut remotes = Vec::new();
    let mut current: Option<String> = None;
    for raw in config.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            current = remote_section_name(line);
            continue;
        }
        let Some(name) = current.as_ref() else {
            continue;
        };
        if let Some(url) = config_value(line, "url") {
            remotes.push((name.clone(), strip_credentials(&url)));
        }
    }
    remotes.sort_by(|left, right| left.0.cmp(&right.0));
    remotes
}

fn remote_section_name(line: &str) -> Option<String> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let rest = inner.strip_prefix("remote ")?;
    let name = rest.trim().trim_matches('"');
    if name.is_empty() {
        None
    } else {
        Some(name.to_owned())
    }
}

fn config_value(line: &str, key: &str) -> Option<String> {
    let (left, right) = line.split_once('=')?;
    if left.trim() != key {
        return None;
    }
    Some(right.trim().to_owned())
}

/// Drops userinfo from `scheme://user:pass@host/...`; leaves scp-style URLs unchanged.
pub(super) fn strip_credentials(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let split_at = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, suffix) = rest.split_at(split_at);
    match authority.rsplit_once('@') {
        Some((_, host)) => format!("{scheme}://{host}{suffix}"),
        None => url.to_owned(),
    }
}
