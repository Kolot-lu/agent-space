//! Line classifiers and skip helpers for the rule-file splitter.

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

pub(super) fn top_level_marker(line: &str) -> Option<usize> {
    if leading_spaces(line) > 3 {
        return None;
    }
    list_marker(line)
}

pub(super) fn sibling_item(line: &str, parent_indent: usize) -> bool {
    list_marker(line).is_some() && leading_spaces(line) <= parent_indent
}

pub(super) fn leading_spaces(line: &str) -> usize {
    line.chars().take_while(|ch| *ch == ' ').count()
}

pub(super) fn is_paragraph_line(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty()
        && atx_heading(line).is_none()
        && top_level_marker(line).is_none()
        && fence_open(line).is_none()
        && !is_table_line(line)
        && !is_include_line(line)
        && !html_comment_start(line)
}

pub(super) fn looks_like_block_break(line: &str) -> bool {
    is_table_line(line) || is_include_line(line) || html_comment_start(line)
}

pub(super) fn skip_noise(lines: &[&str], mut index: usize) -> usize {
    loop {
        if index >= lines.len() {
            return index;
        }
        let line = lines[index];
        if line.trim().is_empty() {
            index += 1;
            continue;
        }
        if let Some(next) = skip_html_comment(lines, index) {
            index = next;
            continue;
        }
        if fence_open(line).is_some() {
            index = skip_fence(lines, index);
            continue;
        }
        if is_table_line(line) {
            index = skip_table(lines, index);
            continue;
        }
        if is_include_line(line) {
            index += 1;
            continue;
        }
        return index;
    }
}

pub(super) fn item_continues(lines: &[&str], index: usize) -> bool {
    let Some(line) = lines.get(index) else {
        return false;
    };
    if line.trim().is_empty() {
        return item_continues(lines, index + 1);
    }
    is_indented(line) || fence_open(line).is_some()
}

pub(super) fn is_indented(line: &str) -> bool {
    line.starts_with(' ') || line.starts_with('\t')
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

fn list_marker(line: &str) -> Option<usize> {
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

fn is_table_line(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

fn skip_table(lines: &[&str], mut index: usize) -> usize {
    while index < lines.len() && is_table_line(lines[index]) {
        index += 1;
    }
    index
}

fn is_include_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with('@') && !trimmed.contains(char::is_whitespace)
}

fn html_comment_start(line: &str) -> bool {
    line.trim_start().starts_with("<!--")
}

fn skip_html_comment(lines: &[&str], start: usize) -> Option<usize> {
    if !html_comment_start(lines[start]) {
        return None;
    }
    let mut index = start;
    while index < lines.len() {
        if lines[index].contains("-->") {
            return Some(index + 1);
        }
        index += 1;
    }
    Some(lines.len())
}

fn skip_fence(lines: &[&str], start: usize) -> usize {
    let Some(open) = fence_open(lines[start]) else {
        return start + 1;
    };
    let mut index = start + 1;
    while index < lines.len() {
        if fence_close(lines[index], open) {
            return index + 1;
        }
        index += 1;
    }
    lines.len()
}
