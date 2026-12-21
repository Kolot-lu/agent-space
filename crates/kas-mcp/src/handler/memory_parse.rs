//! Parse memory tool arguments into domain types.

use crate::format::bad_args;
use crate::resolve::{parse_memory_record_id, parse_task_id};
use crate::tools::args::RememberLinkArgs;
use kas_domain::{MemoryKind, MemoryQuery, RecordLink, SearchKind};
use rmcp::ErrorData as McpError;

/// Parses `remember` kind. `rule` is refused with a tool-level message.
pub(crate) fn parse_remember_kind(raw: &str) -> Result<Result<MemoryKind, String>, McpError> {
    let kind = parse_memory_kind(raw)?;
    if kind == MemoryKind::Rule {
        return Ok(Err("use propose_rule for rules".into()));
    }
    Ok(Ok(kind))
}

/// Parses a `snake_case` memory kind.
pub(crate) fn parse_memory_kind(raw: &str) -> Result<MemoryKind, McpError> {
    match raw.trim() {
        "decision" => Ok(MemoryKind::Decision),
        "contract" => Ok(MemoryKind::Contract),
        "fact" => Ok(MemoryKind::Fact),
        "known_issue" => Ok(MemoryKind::KnownIssue),
        "learning" => Ok(MemoryKind::Learning),
        "rule" => Ok(MemoryKind::Rule),
        other => Err(bad_args(format!("unknown memory kind: {other}"))),
    }
}

/// Parses `snake_case` search kinds; unknown names are a validation error text.
pub(crate) fn parse_search_kinds(raw: Option<&[String]>) -> Result<Vec<SearchKind>, String> {
    let Some(names) = raw else {
        return Ok(Vec::new());
    };
    let mut kinds = Vec::with_capacity(names.len());
    for name in names {
        kinds.push(parse_search_kind(name)?);
    }
    Ok(kinds)
}

fn parse_search_kind(raw: &str) -> Result<SearchKind, String> {
    match raw.trim() {
        "decision" => Ok(SearchKind::Decision),
        "contract" => Ok(SearchKind::Contract),
        "fact" => Ok(SearchKind::Fact),
        "known_issue" => Ok(SearchKind::KnownIssue),
        "learning" => Ok(SearchKind::Learning),
        "rule" => Ok(SearchKind::Rule),
        "symbol" => Ok(SearchKind::Symbol),
        "summary" => Ok(SearchKind::Summary),
        "plan" => Ok(SearchKind::Plan),
        other => Err(format!("unknown search kind: {other}")),
    }
}

/// Builds a [`MemoryQuery`] from tool arguments.
pub(crate) fn memory_query(
    query: String,
    kinds: Vec<SearchKind>,
    path: Option<String>,
    limit: Option<u32>,
) -> MemoryQuery {
    MemoryQuery {
        text: query,
        kinds,
        path: path.filter(|value| !value.trim().is_empty()),
        repo: None,
        limit: limit.map_or(10, |value| usize::try_from(value).unwrap_or(50)),
    }
}

/// Parses `remember` links.
pub(crate) fn parse_record_links(raw: &[RememberLinkArgs]) -> Result<Vec<RecordLink>, McpError> {
    raw.iter().map(parse_record_link).collect()
}

fn parse_record_link(raw: &RememberLinkArgs) -> Result<RecordLink, McpError> {
    match raw {
        RememberLinkArgs::Path { path } => Ok(RecordLink::Path(path.clone())),
        RememberLinkArgs::Task { task } => Ok(RecordLink::Task(parse_task_id(task)?)),
        RememberLinkArgs::Record { record } => {
            Ok(RecordLink::Record(parse_memory_record_id(record)?))
        }
    }
}
