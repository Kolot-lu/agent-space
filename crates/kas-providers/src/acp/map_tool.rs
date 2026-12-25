//! Richer tool-call details from ACP `tool_call_update` fields.
//!
//! Providers send a generic title first ("Terminal", "Read File") and the real details in later
//! updates (`rawInput`, `content`). A refresh carries the new title plus the structured extras
//! the event has fields for: a command's description and an edit's line counts.

use agent_client_protocol::v1::schema::{ToolCallContent, ToolCallUpdateFields};
use serde_json::Value;

/// A later update's details for a tool call already announced.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ToolRefresh {
    pub(super) title: String,
    pub(super) description: Option<String>,
    pub(super) added: Option<u32>,
    pub(super) removed: Option<u32>,
}

/// Details of an update that carries more than a status, if any.
pub(super) fn refresh(fields: &ToolCallUpdateFields) -> Option<ToolRefresh> {
    let diffs = diffs(fields.content.as_deref());
    let counts = (!diffs.is_empty()).then(|| {
        diffs.iter().fold((0usize, 0usize), |(a, r), d| {
            (a + d.new_lines().count(), r + d.old_lines().count())
        })
    });
    let title = command(fields)
        .map(str::to_owned)
        .or_else(|| fields.title.clone().filter(|t| !t.trim().is_empty()))
        .or_else(|| diffs.first().map(|d| format!("Edit {}", d.path)))?;
    Some(ToolRefresh {
        title,
        description: description(fields).map(str::to_owned),
        added: counts.map(|(a, _)| u32::try_from(a).unwrap_or(u32::MAX)),
        removed: counts.map(|(_, r)| u32::try_from(r).unwrap_or(u32::MAX)),
    })
}

/// Plain diff text (`-old` / `+new` lines) for edit results that carry no text output.
pub(super) fn diff_output(content: Option<&[ToolCallContent]>) -> Option<String> {
    let diffs = diffs(content);
    if diffs.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for diff in &diffs {
        lines.extend(diff.old_lines().map(|line| format!("-{line}")));
        lines.extend(diff.new_lines().map(|line| format!("+{line}")));
    }
    Some(lines.join("\n"))
}

fn command(fields: &ToolCallUpdateFields) -> Option<&str> {
    raw_str(fields, "command")
}

fn description(fields: &ToolCallUpdateFields) -> Option<&str> {
    raw_str(fields, "description")
}

fn raw_str<'a>(fields: &'a ToolCallUpdateFields, key: &str) -> Option<&'a str> {
    fields
        .raw_input
        .as_ref()?
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

struct DiffView<'a> {
    path: String,
    old: Option<&'a str>,
    new: &'a str,
}

impl DiffView<'_> {
    fn old_lines(&self) -> impl Iterator<Item = &str> {
        self.old.unwrap_or("").lines()
    }

    fn new_lines(&self) -> impl Iterator<Item = &str> {
        self.new.lines()
    }
}

fn diffs(content: Option<&[ToolCallContent]>) -> Vec<DiffView<'_>> {
    content
        .unwrap_or_default()
        .iter()
        .filter_map(|block| match block {
            ToolCallContent::Diff(diff) => Some(DiffView {
                path: diff.path.display().to_string(),
                old: diff.old_text.as_deref(),
                new: diff.new_text.as_str(),
            }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fields(value: Value) -> ToolCallUpdateFields {
        serde_json::from_value(value).expect("fields")
    }

    #[test]
    fn command_update_keeps_title_plain_and_description_apart() {
        let refreshed = refresh(&fields(json!({
            "rawInput": { "command": "ls -la", "description": "List files" }
        })))
        .expect("refresh");
        assert_eq!(refreshed.title, "ls -la");
        assert_eq!(refreshed.description.as_deref(), Some("List files"));
        assert_eq!((refreshed.added, refreshed.removed), (None, None));
    }

    #[test]
    fn edit_update_carries_counts_and_diff_output() {
        let update = fields(json!({
            "title": "Write /repo/a.txt",
            "content": [{ "type": "diff", "path": "/repo/a.txt", "oldText": "x\ny\n", "newText": "x\nz\nw\n" }]
        }));
        let refreshed = refresh(&update).expect("refresh");
        assert_eq!(refreshed.title, "Write /repo/a.txt");
        assert_eq!((refreshed.added, refreshed.removed), (Some(3), Some(2)));
        assert_eq!(
            diff_output(update.content.as_deref()).as_deref(),
            Some("-x\n-y\n+x\n+z\n+w")
        );
    }

    #[test]
    fn empty_update_has_no_refresh() {
        assert_eq!(refresh(&fields(json!({ "rawInput": {} }))), None);
    }
}
