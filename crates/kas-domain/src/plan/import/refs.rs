//! Paths, symbols and mention keys referenced from a plan line.

const EXTENSIONS: [&str; 14] = [
    "rs", "ts", "tsx", "js", "md", "toml", "json", "py", "go", "sql", "yml", "yaml", "swift", "kt",
];

/// What one line refers to.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Refs {
    pub(super) paths: Vec<String>,
    pub(super) symbols: Vec<String>,
    pub(super) keys: Vec<String>,
}

impl Refs {
    pub(super) fn merge(&mut self, other: Self) {
        for (mine, theirs) in [
            (&mut self.paths, other.paths),
            (&mut self.symbols, other.symbols),
            (&mut self.keys, other.keys),
        ] {
            for item in theirs {
                if !mine.contains(&item) {
                    mine.push(item);
                }
            }
        }
    }
}

/// Repo-relative form of `raw`, or `None` for absolute, parent-escaping or empty paths.
pub(super) fn clean_path(raw: &str) -> Option<String> {
    let mut path = raw.trim().trim_start_matches("./").replace('\\', "/");
    if let Some((head, tail)) = path.rsplit_once(':')
        && !tail.is_empty()
        && tail.chars().all(|c| c.is_ascii_digit())
    {
        path.truncate(head.len());
    }
    let bad = path.is_empty()
        || path.starts_with('/')
        || path.contains("://")
        || path.chars().nth(1) == Some(':')
        || path.split('/').any(|part| part == ".." || part.is_empty());
    (!bad).then_some(path)
}

fn looks_like_path(span: &str) -> bool {
    if span.contains(char::is_whitespace) || span.contains('(') {
        return false;
    }
    let base = span.rsplit('/').next().unwrap_or(span);
    let base = base.split(':').next().unwrap_or(base);
    span.contains('/')
        || base
            .rsplit_once('.')
            .is_some_and(|(stem, ext)| !stem.is_empty() && EXTENSIONS.contains(&ext))
}

fn symbol_of(span: &str) -> Option<String> {
    let name = span.trim_end_matches("()");
    let last = name.rsplit([':', '.']).next().unwrap_or(name);
    let valid = last.len() >= 3
        && last
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
        && last.chars().all(|c| c.is_alphanumeric() || c == '_')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_:.".contains(c));
    valid.then(|| last.to_owned())
}

/// Mention keys: `#123` and tracker keys such as `ABC-12` or `P2-14` (1–10 capital letters, optional
/// digits, `-`, digits), never glued to a preceding letter or digit. `UTF-8` also matches; that is
/// harmless because a key only counts when a commit subject names it too.
fn mention_keys(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let digits_at = |from: usize| {
        chars[from.min(chars.len())..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count()
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let boundary = i == 0 || !chars[i - 1].is_alphanumeric();
        if boundary && chars[i] == '#' && digits_at(i + 1) > 0 {
            let end = i + 1 + digits_at(i + 1);
            out.push(chars[i..end].iter().collect());
            i = end;
            continue;
        }
        if boundary && chars[i].is_ascii_uppercase() {
            let letters = chars[i..]
                .iter()
                .take_while(|c| c.is_ascii_uppercase())
                .count();
            let mid = i + letters + digits_at(i + letters);
            if letters <= 10 && chars.get(mid) == Some(&'-') && digits_at(mid + 1) > 0 {
                let end = mid + 1 + digits_at(mid + 1);
                out.push(chars[i..end].iter().collect());
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Refs of one line: backtick spans, local md links, `ABC-12` / `#12` keys.
pub(super) fn parse_refs(line: &str) -> Refs {
    let mut refs = Refs::default();
    for (i, span) in line.split('`').enumerate() {
        if i % 2 == 0 {
            continue;
        }
        if looks_like_path(span) {
            if let Some(path) = clean_path(span)
                && !refs.paths.contains(&path)
            {
                refs.paths.push(path);
            }
        } else if let Some(symbol) = symbol_of(span)
            && !refs.symbols.contains(&symbol)
        {
            refs.symbols.push(symbol);
        }
    }
    let mut rest = line;
    while let Some(at) = rest.find("](") {
        let after = &rest[at + 2..];
        let Some(end) = after.find(')') else { break };
        let target = after[..end].split('#').next().unwrap_or("");
        if !target.is_empty()
            && !target.contains("://")
            && let Some(path) = clean_path(target)
            && !refs.paths.contains(&path)
        {
            refs.paths.push(path);
        }
        rest = &after[end..];
    }
    refs.keys = mention_keys(&super::text::outside_code(line));
    refs
}

/// Why a plan file path was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlanPathError {
    /// Absolute, empty, or containing `..`.
    #[error("path is not repo-relative")]
    NotRelative,
    /// A protected `.env*` file.
    #[error("path is a protected env file")]
    Protected,
    /// Not a `.md` / `.markdown` / `.txt` file.
    #[error("path is not a .md/.markdown/.txt file")]
    NotPlanFile,
}

/// Checks a plan file path given by a caller: repo-relative, no `..`, not a protected `.env*`
/// file and a `.md` / `.markdown` / `.txt` file. Returns the cleaned path.
///
/// # Errors
/// [`PlanPathError`] naming why the path is refused.
pub fn check_plan_file_path(raw: &str) -> Result<String, PlanPathError> {
    let path = clean_path(raw).ok_or(PlanPathError::NotRelative)?;
    if path.split('/').any(crate::is_protected_env_name) {
        return Err(PlanPathError::Protected);
    }
    let ext = path.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    match ext.as_deref() {
        Some("md" | "markdown" | "txt") => Ok(path),
        _ => Err(PlanPathError::NotPlanFile),
    }
}
