//! Signature, documentation and body truncation for extracted symbols.

use tree_sitter::Node;

/// Maximum characters kept in a signature or doc paragraph.
pub(crate) const TEXT_MAX_CHARS: usize = 300;
/// Maximum bytes kept in a symbol body.
pub(crate) const BODY_MAX_BYTES: usize = 1600;

/// Collapses whitespace and cuts `text` to [`TEXT_MAX_CHARS`].
#[must_use]
pub(crate) fn collapse_and_cut(text: &str) -> String {
    cut_chars(&collapse_ws(text), TEXT_MAX_CHARS)
}

/// Collapses runs of whitespace to a single space.
#[must_use]
pub(crate) fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cuts `text` to `max` characters, appending `…` when truncated.
#[must_use]
pub(crate) fn cut_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let keep = max.saturating_sub(1);
    let mut out: String = text.chars().take(keep).collect();
    out.push('…');
    out
}

/// Truncates `text` to `max` bytes at a character boundary.
#[must_use]
pub(crate) fn cut_bytes(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

/// Source text of `node`.
#[must_use]
pub(crate) fn node_text<'a>(source: &'a str, node: Node<'_>) -> &'a str {
    source.get(node.start_byte()..node.end_byte()).unwrap_or("")
}

/// One-line signature: definition text up to the body start.
#[must_use]
pub(crate) fn signature_of(source: &str, node: Node<'_>, python: bool) -> String {
    let full = node_text(source, node);
    let cut = body_offset(node, python).map_or(full.len(), |start| {
        start.saturating_sub(node.start_byte()).min(full.len())
    });
    collapse_and_cut(full.get(..cut).unwrap_or(full))
}

fn body_offset(node: Node<'_>, python: bool) -> Option<usize> {
    if let Some(found) = body_offset_here(node, python) {
        return Some(found);
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if let Some(found) = body_offset(child, python) {
            return Some(found);
        }
    }
    None
}

fn body_offset_here(node: Node<'_>, python: bool) -> Option<usize> {
    if let Some(body) = node.child_by_field_name("body") {
        return Some(adjust_python_colon(node, body.start_byte(), python));
    }
    first_child_kind(node, "block")
        .or_else(|| first_child_kind(node, "statement_block"))
        .or_else(|| arrow_body(node))
}

fn adjust_python_colon(node: Node<'_>, body_start: usize, python: bool) -> usize {
    if !python {
        return body_start;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == ":" {
            return child.start_byte();
        }
    }
    body_start
}

fn first_child_kind(node: Node<'_>, kind: &str) -> Option<usize> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|child| child.kind() == kind)
        .map(|child| child.start_byte())
}

fn arrow_body(node: Node<'_>) -> Option<usize> {
    if node.kind() == "arrow_function" {
        return first_child_kind(node, "=>");
    }
    let value = node.child_by_field_name("value")?;
    if value.kind() == "arrow_function" {
        first_child_kind(value, "=>").or(Some(value.start_byte()))
    } else {
        None
    }
}

/// First documentation paragraph preceding `node`, if any.
#[must_use]
pub(crate) fn doc_of(source: &str, node: Node<'_>, python: bool) -> Option<String> {
    if python && let Some(doc) = python_docstring(source, node) {
        return Some(doc);
    }
    let raw = preceding_comment(source, node)?;
    let cleaned = clean_comment(&raw);
    let paragraph = first_paragraph(&cleaned);
    if paragraph.is_empty() {
        None
    } else {
        Some(cut_chars(&paragraph, TEXT_MAX_CHARS))
    }
}

fn python_docstring(source: &str, node: Node<'_>) -> Option<String> {
    let body = node.child_by_field_name("body")?;
    let mut cursor = body.walk();
    let first = body.named_children(&mut cursor).next()?;
    let string_node = docstring_string(first)?;
    let text = strip_python_string(node_text(source, string_node));
    let paragraph = first_paragraph(&text);
    if paragraph.is_empty() {
        None
    } else {
        Some(cut_chars(&paragraph, TEXT_MAX_CHARS))
    }
}

fn docstring_string(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() == "string" {
        return Some(node);
    }
    if node.kind() == "expression_statement" {
        let mut cursor = node.walk();
        return node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "string");
    }
    None
}

fn strip_python_string(raw: &str) -> String {
    let trimmed = raw.trim();
    for quote in ["\"\"\"", "'''", "\"", "'"] {
        if let Some(inner) = trimmed
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner.trim().to_owned();
        }
    }
    trimmed.to_owned()
}

fn preceding_comment(source: &str, node: Node<'_>) -> Option<String> {
    let mut comments = Vec::new();
    let mut current = node.prev_named_sibling();
    while let Some(sibling) = current {
        if is_skippable_attr(sibling) {
            current = sibling.prev_named_sibling();
            continue;
        }
        if sibling.kind() != "comment"
            && sibling.kind() != "line_comment"
            && sibling.kind() != "block_comment"
        {
            break;
        }
        comments.push(node_text(source, sibling).to_owned());
        current = sibling.prev_named_sibling();
    }
    if comments.is_empty() {
        return None;
    }
    comments.reverse();
    Some(comments.join("\n"))
}

fn is_skippable_attr(node: Node<'_>) -> bool {
    matches!(node.kind(), "attribute_item" | "inner_attribute_item")
}

fn clean_comment(raw: &str) -> String {
    raw.lines()
        .map(clean_comment_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn clean_comment_line(line: &str) -> String {
    let trimmed = line.trim();
    let stripped = trimmed
        .strip_prefix("///")
        .or_else(|| trimmed.strip_prefix("//!"))
        .or_else(|| trimmed.strip_prefix("/**"))
        .or_else(|| trimmed.strip_prefix("/*"))
        .or_else(|| trimmed.strip_prefix("//"))
        .or_else(|| trimmed.strip_prefix('#'))
        .unwrap_or(trimmed);
    stripped
        .trim()
        .trim_end_matches("*/")
        .trim_start_matches('*')
        .trim()
        .to_owned()
}

fn first_paragraph(text: &str) -> String {
    let mut lines = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !lines.is_empty() {
                break;
            }
            continue;
        }
        lines.push(line.trim());
    }
    collapse_ws(&lines.join(" "))
}

/// Full definition text truncated to [`BODY_MAX_BYTES`].
#[must_use]
pub(crate) fn body_of(source: &str, node: Node<'_>) -> String {
    cut_bytes(node_text(source, node), BODY_MAX_BYTES)
}

#[cfg(test)]
mod tests {
    use super::{collapse_and_cut, cut_bytes, cut_chars};

    #[test]
    fn collapse_and_cut_signature() {
        assert_eq!(collapse_and_cut("fn   foo(  a: i32 )"), "fn foo( a: i32 )");
        let long = "a".repeat(400);
        let cut = cut_chars(&long, 300);
        assert_eq!(cut.chars().count(), 300);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn cut_bytes_respects_char_boundary() {
        let text = "привет";
        let cut = cut_bytes(text, 5);
        assert!(cut.len() <= 5);
        assert!(text.starts_with(&cut));
    }
}
