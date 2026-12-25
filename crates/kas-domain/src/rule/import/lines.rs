//! Line filters for section import: what is dropped, what counts as rule text.

use super::scan::{atx_heading, list_marker};

/// Checklist item (`- [ ] …`, `- [x] …`, or a bare `[ ] …`): review steps, not rules.
pub(super) fn is_checklist(line: &str) -> bool {
    let rest = strip_marker(line);
    ["[ ]", "[x]", "[X]"]
        .iter()
        .any(|box_text| rest.starts_with(box_text))
}

/// Line that is only links, images, autolinks or bare URLs plus punctuation.
pub(super) fn is_link_only(line: &str) -> bool {
    let rest = strip_marker(line);
    if rest.is_empty() || !has_link(rest) {
        return false;
    }
    !without_links(rest).chars().any(char::is_alphanumeric)
}

/// Lead-in that only introduces what follows ("Do this instead:").
pub(super) fn is_lead_in(line: &str) -> bool {
    strip_marker(line)
        .trim_end_matches(['*', '_', ' '])
        .ends_with(':')
}

/// Words that carry rule text on a kept line: none for headings and lead-ins.
pub(super) fn text_words(line: &str) -> usize {
    if atx_heading(line).is_some() || is_lead_in(line) {
        return 0;
    }
    strip_marker(line)
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count()
}

fn strip_marker(line: &str) -> &str {
    let trimmed = line.trim();
    match list_marker(trimmed) {
        Some(len) => trimmed.get(len..).unwrap_or("").trim_start(),
        None => trimmed,
    }
}

fn has_link(text: &str) -> bool {
    text.contains("](") || text.contains("://") || text.starts_with('<')
}

/// `text` with `[label](target)`, `![alt](src)`, `<…>` and `scheme://…` words removed.
fn without_links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = skip_link(rest) {
            rest = after;
            continue;
        }
        if let Some(after) = rest
            .strip_prefix('<')
            .and_then(|inner| inner.split_once('>').map(|(_, tail)| tail))
        {
            rest = after;
            continue;
        }
        let mut chars = rest.chars();
        if let Some(ch) = chars.next() {
            out.push(ch);
        }
        rest = chars.as_str();
    }
    out.split_whitespace()
        .filter(|word| !word.contains("://"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn skip_link(text: &str) -> Option<&str> {
    let text = text.strip_prefix('!').unwrap_or(text);
    let inner = text.strip_prefix('[')?;
    let (_, after_label) = inner.split_once("](")?;
    after_label.split_once(')').map(|(_, tail)| tail)
}

#[cfg(test)]
mod tests {
    use super::{is_checklist, is_lead_in, is_link_only, text_words};

    #[test]
    fn checklist_link_only_and_lead_in_lines_are_recognised() {
        assert!(is_checklist("- [ ] PII minimized in responses"));
        assert!(is_checklist("* [x] done item"));
        assert!(!is_checklist("- Keep the tests green"));
        assert!(is_link_only("- [Guide](../tmp/abc/guide.md)"));
        assert!(is_link_only(
            "- <https://example.com/x>, https://example.com/y"
        ));
        assert!(!is_link_only(
            "Read [the guide](docs/guide.md) before editing."
        ));
        assert!(!is_link_only("Plain text line"));
        assert!(is_lead_in("Do this instead:"));
        assert!(is_lead_in("- **Each module must follow:**"));
        assert!(!is_lead_in("Never use unwrap in library code."));
        assert_eq!(text_words("Each src/modules/<name>/ must follow:"), 0);
        assert_eq!(text_words("## Heading words"), 0);
        assert_eq!(text_words("- No unwrap here"), 3);
    }
}
