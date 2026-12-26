//! Summary DTO of a plan import (the parsed plan stays on the daemon).

use kas_domain::{ChangeKind, ImportStatus, ParsedPlan, Reconciliation};
use kas_protocol::{ChangeKindDto, ImportMismatchDto, ImportPlanSummaryDto};

const MAX_SHOWN: usize = 50;

fn verdict_name(verdict: Reconciliation) -> &'static str {
    match verdict {
        Reconciliation::MarkedDoneLooksMissing => "marked_done_looks_missing",
        Reconciliation::MarkedTodoLooksDone => "marked_todo_looks_done",
        Reconciliation::Confirmed => "confirmed",
        Reconciliation::Unknown => "unknown",
    }
}

/// Plan imports and the project icon (kept apart so `kind_out` stays short).
pub(super) fn project_kind_out(kind: &ChangeKind) -> ChangeKindDto {
    match kind {
        ChangeKind::ImportPlan { plan, verdicts } => import_plan_out(plan, verdicts),
        ChangeKind::SetProjectIcon { repo, relative } => ChangeKindDto::SetProjectIcon {
            repo: kas_protocol::RepoId::new(repo.to_string()),
            relative: relative.to_string_lossy().into_owned(),
        },
        other => super::kind::kind_out(other),
    }
}

fn import_plan_out(plan: &ParsedPlan, verdicts: &[Reconciliation]) -> ChangeKindDto {
    let count = |s: ImportStatus| plan.tasks.iter().filter(|t| t.status == s).count();
    let mut files: Vec<String> = Vec::new();
    for source in plan
        .tasks
        .iter()
        .map(|t| &t.source)
        .chain(plan.nodes.iter().map(|n| &n.source))
    {
        if !files.contains(&source.file) {
            files.push(source.file.clone());
        }
    }
    let mismatches: Vec<ImportMismatchDto> = plan
        .tasks
        .iter()
        .zip(verdicts)
        .filter(|(_, v)| {
            matches!(
                v,
                Reconciliation::MarkedDoneLooksMissing | Reconciliation::MarkedTodoLooksDone
            )
        })
        .map(|(task, verdict)| ImportMismatchDto {
            title: task.title.clone(),
            file: task.source.file.clone(),
            line: task.source.line,
            verdict: verdict_name(*verdict).to_owned(),
        })
        .collect();
    let total = u32::try_from(mismatches.len()).unwrap_or(u32::MAX);
    let shown: Vec<ImportMismatchDto> = mismatches.into_iter().take(MAX_SHOWN).collect();
    let more = total.saturating_sub(u32::try_from(shown.len()).unwrap_or(u32::MAX));
    let n = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
    ChangeKindDto::ImportPlan {
        summary: ImportPlanSummaryDto {
            phases: n(plan.phases.len()),
            nodes: n(plan.nodes.len()),
            tasks: n(plan.tasks.len()),
            done: n(count(ImportStatus::Done)),
            in_progress: n(count(ImportStatus::InProgress)),
            files,
            mismatches: shown,
            more_mismatches: more,
        },
    }
}
