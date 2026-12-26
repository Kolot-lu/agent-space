//! Line classification for plan markdown.

/// Checkbox state of a list item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Check {
    Todo,
    Doing,
    Done,
}

/// One classified source line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Line<'a> {
    Heading {
        level: u8,
        text: &'a str,
    },
    Item {
        indent: usize,
        check: Option<Check>,
        text: &'a str,
    },
    Text {
        indent: usize,
        text: &'a str,
    },
    Blank,
}

fn indent_of(raw: &str) -> usize {
    raw.chars()
        .take_while(|c| c.is_whitespace())
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

fn item_body(trimmed: &str) -> Option<&str> {
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(bullet) {
            return Some(rest);
        }
    }
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = &trimmed[digits..];
    rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))
}

fn checkbox(body: &str) -> (Option<Check>, &str) {
    let mut chars = body.chars();
    if chars.next() != Some('[') {
        return (None, body);
    }
    let (Some(mark), Some(']')) = (chars.next(), chars.next()) else {
        return (None, body);
    };
    let check = match mark {
        'x' | 'X' => Check::Done,
        '~' => Check::Doing,
        ' ' => Check::Todo,
        _ => return (None, body),
    };
    (Some(check), chars.as_str().trim_start())
}

/// Classifies `raw`. Lines inside code fences are the caller's concern.
pub(super) fn classify(raw: &str) -> Line<'_> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Line::Blank;
    }
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
        let text = trimmed[hashes..].trim().trim_end_matches('#').trim();
        return Line::Heading {
            level: u8::try_from(hashes).unwrap_or(6),
            text,
        };
    }
    let indent = indent_of(raw);
    if let Some(body) = item_body(trimmed) {
        let (check, text) = checkbox(body.trim());
        return Line::Item {
            indent,
            check,
            text,
        };
    }
    Line::Text {
        indent,
        text: trimmed,
    }
}

/// True for a code-fence line.
pub(super) fn is_fence(raw: &str) -> bool {
    let trimmed = raw.trim_start();
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}
