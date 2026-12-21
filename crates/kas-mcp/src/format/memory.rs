//! Short text formatting for memory MCP tools.

use super::format_sender;
use kas_domain::{
    ChunkSource, CodeMapSlice, MemoryKind, MemoryRecord, PlanRef, Project, RecordLink,
    RecordStatus, RepoId, RepoPath, SearchHit, SearchMode, SearchResults, SummaryView, Symbol,
    format_repo_path,
};

/// Default overview code-map token budget.
pub(crate) const OVERVIEW_CODE_MAP_BUDGET: u32 = 400;

/// One code-map line: `path:line kind signature`.
#[must_use]
pub(crate) fn format_symbol(project: &Project, symbol: &Symbol) -> String {
    format!(
        "{}:{} {} {}",
        display_path(project, symbol.repo, &symbol.path),
        symbol.line_start,
        symbol.kind.label(),
        symbol.signature
    )
}

/// Ranked signatures, plus a truncation mark when the slice was cut.
#[must_use]
pub(crate) fn format_code_map(project: &Project, slice: &CodeMapSlice) -> String {
    if slice.symbols.is_empty() && !slice.truncated {
        return "(no symbols)".into();
    }
    let mut lines: Vec<String> = slice
        .symbols
        .iter()
        .map(|symbol| format_symbol(project, symbol))
        .collect();
    if slice.truncated {
        lines.push("… truncated".into());
    }
    lines.join("\n")
}

/// MCP note when a summary is missing and a background write was queued.
#[must_use]
pub(crate) fn format_summary_pending(path: &str) -> String {
    let label = if path.is_empty() {
        "project overview"
    } else {
        path
    };
    format!("summary of {label} is being written; ask again in a minute")
}

/// Summary text, with a `(stale)` note when the cached tree hash is outdated.
#[must_use]
pub(crate) fn format_module_summary(view: &SummaryView) -> String {
    if view.stale {
        format!("{}\n(stale)", view.summary.text)
    } else {
        view.summary.text.clone()
    }
}

/// Project line, optional overview summary, then the top of the code map.
#[must_use]
pub(crate) fn format_project_memory_overview(
    project: &Project,
    project_line: &str,
    overview: Option<&SummaryView>,
    map: &CodeMapSlice,
) -> String {
    let mut parts = vec![project_line.to_owned()];
    if let Some(view) = overview {
        parts.push(format_module_summary(view));
    }
    parts.push(format_code_map(project, map));
    parts.join("\n")
}

/// Numbered search hits and the mode line.
#[must_use]
pub(crate) fn format_search_results(project: &Project, results: &SearchResults) -> String {
    let mut lines: Vec<String> = results
        .hits
        .iter()
        .enumerate()
        .map(|(index, hit)| format_search_hit(project, index.saturating_add(1), hit))
        .collect();
    lines.push(format_search_mode(results.mode));
    lines.join("\n")
}

/// Full authored record.
#[must_use]
pub(crate) fn format_memory_record(record: &MemoryRecord) -> String {
    let tags = if record.tags().is_empty() {
        "-".into()
    } else {
        record.tags().join(", ")
    };
    let links = if record.links().is_empty() {
        "-".into()
    } else {
        record
            .links()
            .iter()
            .map(format_record_link)
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "id={}\nkind={}\nstatus={}\ntitle={}\nbody={}\ntags={tags}\nlinks={links}\nsupersedes={}\nsuperseded_by={}\nauthor={}\ncreated_at={}",
        record.id(),
        memory_kind_label(record.kind()),
        record_status_label(record.status()),
        record.title(),
        record.body(),
        optional_id(record.supersedes()),
        optional_id(record.superseded_by()),
        format_sender(record.author()),
        record.created_at()
    )
}

fn format_search_hit(project: &Project, index: usize, hit: &SearchHit) -> String {
    format!(
        "{index}. [{}] {} — {} ({})",
        hit.kind.label(),
        hit.title,
        hit.snippet,
        format_chunk_source(project, hit.repo, &hit.source)
    )
}

fn format_search_mode(mode: SearchMode) -> String {
    match mode {
        SearchMode::Hybrid => "mode: hybrid".into(),
        SearchMode::KeywordOnly => {
            "mode: keyword-only (semantic search is off or not ready)".into()
        }
    }
}

fn format_chunk_source(project: &Project, repo: Option<RepoId>, source: &ChunkSource) -> String {
    match source {
        ChunkSource::Record(id) => id.to_string(),
        ChunkSource::Symbol { path, qualified } => {
            format!("{}:{qualified}", display_path(project, repo, path))
        }
        ChunkSource::Summary { path } if path.is_empty() => "overview".into(),
        ChunkSource::Summary { path } => display_path(project, repo, path),
        ChunkSource::Plan(plan) => format_plan_ref(*plan),
    }
}

fn display_path(project: &Project, repo: Option<RepoId>, path: &str) -> String {
    match repo {
        Some(repo) => format_repo_path(
            project,
            &RepoPath {
                repo,
                path: path.to_owned(),
            },
        ),
        None => path.to_owned(),
    }
}

fn format_plan_ref(plan: PlanRef) -> String {
    match plan {
        PlanRef::Node(id) => format!("plan node {}", short_id(&id.to_string())),
        PlanRef::Phase(id) => format!("plan phase {}", short_id(&id.to_string())),
        PlanRef::Task(id) => format!("plan task {}", short_id(&id.to_string())),
    }
}

fn short_id(id: &str) -> String {
    id.chars().filter(|ch| *ch != '-').take(8).collect()
}

fn format_record_link(link: &RecordLink) -> String {
    match link {
        RecordLink::Path(path) => format!("path:{path}"),
        RecordLink::Task(id) => format!("task:{id}"),
        RecordLink::Record(id) => format!("record:{id}"),
    }
}

fn memory_kind_label(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::Decision => "decision",
        MemoryKind::Contract => "contract",
        MemoryKind::Fact => "fact",
        MemoryKind::KnownIssue => "known_issue",
        MemoryKind::Learning => "learning",
        MemoryKind::Rule => "rule",
    }
}

fn record_status_label(status: RecordStatus) -> &'static str {
    match status {
        RecordStatus::Active => "active",
        RecordStatus::Proposed => "proposed",
        RecordStatus::Superseded => "superseded",
        RecordStatus::Retired => "retired",
    }
}

fn optional_id(id: Option<kas_domain::MemoryRecordId>) -> String {
    id.map_or_else(|| "-".into(), |value| value.to_string())
}
