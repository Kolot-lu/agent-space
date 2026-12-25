//! Line classifiers for the rule-file splitter.

/// `(level, text)` for an ATX heading.
pub(super) fn atx_heading(line: &str) -> Option<(usize, &str)> {
    let trimmed = line.trim_start();
    if leading_spaces(line) > 3 {
        return None;
    }
    let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = trimmed.get(hashes..)?;
    if !rest.starts_with(' ') && !rest.is_empty() {
        return None;
    }
    Some((hashes, rest.trim()))
}

fn leading_spaces(line: &str) -> usize {
    line.chars().take_while(|ch| *ch == ' ').count()
}

pub(super) fn fence_open(line: &str) -> Option<&'static str> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("```") {
        Some("```")
    } else if trimmed.starts_with("~~~") {
        Some("~~~")
    } else {
        None
    }
}

pub(super) fn fence_close(line: &str, open: &str) -> bool {
    line.trim_start().starts_with(open)
}

/// Byte length of a leading list marker (`- `, `* `, `+ `, `1. `, `1) `) with its indent.
pub(super) fn list_marker(line: &str) -> Option<usize> {
    let trimmed = line.trim_start();
    for marker in ["- ", "* ", "+ "] {
        if trimmed.starts_with(marker) {
            return Some(line.len() - trimmed.len() + marker.len());
        }
    }
    ordered_marker(trimmed).map(|len| line.len() - trimmed.len() + len)
}

fn ordered_marker(trimmed: &str) -> Option<usize> {
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = trimmed.get(digits..)?;
    if rest.starts_with(". ") || rest.starts_with(") ") {
        Some(digits + 2)
    } else {
        None
    }
}

/// `@path` include line.
pub(super) fn is_include_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with('@') && !trimmed.contains(char::is_whitespace)
}

/// Line that opens an HTML comment.
pub(super) fn html_comment_start(line: &str) -> bool {
    line.trim_start().starts_with("<!--")
}
