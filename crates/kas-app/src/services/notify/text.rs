//! Plain-words text for notices: names only, never code, paths or secret-looking tokens.

pub(super) const MAX_CHARS: usize = 120;

/// Reduces a name or title to one short plain line.
pub(super) fn plain(text: &str) -> String {
    let words: Vec<&str> = text
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .filter(|word| !looks_unsafe(word))
        .collect();
    cap(&words.join(" "))
}

/// Cuts to [`MAX_CHARS`] characters, ending with an ellipsis when cut.
pub(super) fn cap(text: &str) -> String {
    if text.chars().count() <= MAX_CHARS {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(MAX_CHARS - 1).collect();
    cut.push('…');
    cut
}

fn looks_unsafe(word: &str) -> bool {
    word.contains('`')
        || word.contains('/')
        || word.contains('\\')
        || word.contains("://")
        || word.contains('=')
        || word.starts_with('~')
        || is_token_like(word)
}

fn is_token_like(word: &str) -> bool {
    let core = word.trim_matches(|c: char| !c.is_alphanumeric());
    core.chars().count() >= 20
        && core
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && core.chars().any(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_paths_code_and_tokens() {
        let text = "Fix /Users/me/app `rm -rf` sk_live_abcdefghij1234567890 login";
        assert_eq!(plain(text), "Fix login");
    }

    #[test]
    fn caps_long_text() {
        let long = "word ".repeat(80);
        assert_eq!(plain(&long).chars().count(), MAX_CHARS);
    }

    #[test]
    fn keeps_only_the_first_line() {
        assert_eq!(plain("Add export\nsecond line"), "Add export");
    }
}
