//! One-line timeline titles, capped at 120 characters.

const TITLE_MAX: usize = 120;

/// First line of `text`, trimmed, at most [`TITLE_MAX`] characters.
#[must_use]
pub(super) fn first_line_title(text: &str) -> String {
    let line = text.lines().next().unwrap_or("").trim();
    clip_title(line)
}

/// One-line title at most [`TITLE_MAX`] characters, with an ellipsis when cut.
#[must_use]
pub(super) fn clip_title(text: &str) -> String {
    let count = text.chars().count();
    if count <= TITLE_MAX {
        return text.to_owned();
    }
    let mut clipped: String = text.chars().take(TITLE_MAX - 1).collect();
    clipped.push('…');
    clipped
}

#[cfg(test)]
mod tests {
    use super::{TITLE_MAX, clip_title, first_line_title};

    #[test]
    fn first_line_and_ellipsis() {
        assert_eq!(first_line_title("  hello\nworld"), "hello");
        let long = "a".repeat(TITLE_MAX + 5);
        let clipped = clip_title(&long);
        assert_eq!(clipped.chars().count(), TITLE_MAX);
        assert!(clipped.ends_with('…'));
    }
}
