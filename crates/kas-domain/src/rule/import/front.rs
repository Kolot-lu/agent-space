//! Hand-parsed YAML front matter (`globs`, `alwaysApply`) for rule files.

use super::RuleFileFormat;
use super::glob_scope;
use crate::rule::RuleScope;

/// File-level scope after reading front matter, plus the body that follows it.
pub(super) struct FrontMatter {
    pub scope: RuleScope,
    pub applies_to: Vec<String>,
    /// `.mdc` `description:` value, when set.
    pub description: Option<String>,
    pub body: String,
    pub body_start_line: u32,
}

/// Reads leading `---` … `---` when present. `.md` files never take a glob from it.
pub(super) fn read_front_matter(format: RuleFileFormat, text: &str) -> FrontMatter {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some((yaml, rest, body_start_line)) = split_block(text) else {
        return FrontMatter {
            scope: RuleScope::Project,
            applies_to: Vec::new(),
            description: None,
            body: text.to_owned(),
            body_start_line: 1,
        };
    };
    if format != RuleFileFormat::CursorMdc {
        return FrontMatter {
            scope: RuleScope::Project,
            applies_to: Vec::new(),
            description: None,
            body: rest.to_owned(),
            body_start_line,
        };
    }
    let parsed = parse_keys(yaml);
    let (scope, applies_to) = scope_from_keys(&parsed);
    FrontMatter {
        scope,
        applies_to,
        description: parsed.description,
        body: rest.to_owned(),
        body_start_line,
    }
}

struct ParsedKeys {
    globs: Vec<String>,
    always_apply: bool,
    description: Option<String>,
}

fn split_block(text: &str) -> Option<(&str, &str, u32)> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end_matches(['\r', '\n']).trim() != "---" {
        return None;
    }
    let mut consumed = first.len();
    let mut yaml_end = consumed;
    let mut line_no = 1_u32;
    for line in lines {
        line_no = line_no.saturating_add(1);
        let trimmed = line.trim_end_matches(['\r', '\n']).trim();
        consumed = consumed.saturating_add(line.len());
        if trimmed == "---" {
            let yaml = &text[first.len()..yaml_end];
            let rest = &text[consumed..];
            return Some((yaml, rest, line_no.saturating_add(1)));
        }
        yaml_end = consumed;
    }
    None
}

fn parse_keys(yaml: &str) -> ParsedKeys {
    let mut globs = Vec::new();
    let mut always_apply = false;
    let mut description = None;
    let mut in_glob_list = false;
    for raw in yaml.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if in_glob_list {
            if let Some(item) = list_item(trimmed) {
                globs.push(unquote(item));
                continue;
            }
            in_glob_list = false;
        }
        if let Some(value) = key_value(trimmed, "description") {
            description = Some(unquote(value)).filter(|text| !text.is_empty());
            continue;
        }
        if let Some(value) = key_value(trimmed, "alwaysApply") {
            always_apply = is_true(value);
            continue;
        }
        if let Some(value) = key_value(trimmed, "globs") {
            if value.is_empty() {
                in_glob_list = true;
            } else {
                globs.extend(comma_globs(value));
            }
        }
    }
    ParsedKeys {
        globs,
        always_apply,
        description,
    }
}

fn scope_from_keys(parsed: &ParsedKeys) -> (RuleScope, Vec<String>) {
    let valid: Vec<String> = parsed
        .globs
        .iter()
        .filter(|pattern| glob_scope(pattern).is_some())
        .cloned()
        .collect();
    if parsed.always_apply || valid.is_empty() {
        return (RuleScope::Project, Vec::new());
    }
    if valid.len() == 1 {
        let scope = glob_scope(&valid[0]).unwrap_or(RuleScope::Project);
        return (scope, Vec::new());
    }
    (RuleScope::Project, valid)
}

fn key_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(key)?;
    let rest = rest.trim_start();
    rest.strip_prefix(':').map(str::trim)
}

fn list_item(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('-')?;
    let rest = rest.trim_start();
    if rest.is_empty() { None } else { Some(rest) }
}

fn comma_globs(value: &str) -> Vec<String> {
    unquote(value)
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn unquote(value: &str) -> String {
    let value = value.trim();
    let bytes = value.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        value[1..value.len() - 1].to_owned()
    } else {
        value.to_owned()
    }
}

fn is_true(value: &str) -> bool {
    matches!(unquote(value).to_ascii_lowercase().as_str(), "true" | "yes")
}
