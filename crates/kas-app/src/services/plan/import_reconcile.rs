//! Evidence loading and the reconcile pass over imported tasks.

use super::import_service::PlanImportService;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult};
use kas_domain::{
    Evidence, ImportStatus, ParsedPlan, PhaseId, PlanNodeId, Project, ProjectId, Reconciliation,
    SourceRef, Task, TaskStatus, reconcile_spec, worst_verdict,
};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

const GIT_SUBJECTS: usize = 2000;
/// Most mismatches listed in one answer.
pub const MAX_MISMATCHES: usize = 50;

/// One item whose markdown status disagrees with the evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanMismatch {
    /// Task title.
    pub title: String,
    /// Where it came from.
    pub source: SourceRef,
    /// What the check found.
    pub verdict: Reconciliation,
}

impl PlanMismatch {
    /// `title (file:line): verdict`, the title cut to 60 characters.
    #[must_use]
    pub fn line(&self) -> String {
        let title: String = self.title.chars().take(60).collect();
        let word = match self.verdict {
            Reconciliation::MarkedDoneLooksMissing => "marked done, looks missing",
            Reconciliation::MarkedTodoLooksDone => "marked todo, looks done",
            Reconciliation::Confirmed => "confirmed",
            Reconciliation::Unknown => "unknown",
        };
        format!(
            "{title} ({}:{}): {word}",
            self.source.file, self.source.line
        )
    }

    pub(super) fn from_import(plan: &ParsedPlan, verdicts: &[Reconciliation]) -> Vec<Self> {
        plan.tasks
            .iter()
            .zip(verdicts)
            .filter(|(_, v)| is_mismatch(**v))
            .map(|(t, v)| Self {
                title: t.title.clone(),
                source: t.source.clone(),
                verdict: *v,
            })
            .collect()
    }
}

pub(super) fn is_mismatch(verdict: Reconciliation) -> bool {
    matches!(
        verdict,
        Reconciliation::MarkedDoneLooksMissing | Reconciliation::MarkedTodoLooksDone
    )
}

/// `"\nMismatches: N\n  - title (file:line): verdict"…`, capped. Empty text when none.
pub(super) fn mismatch_lines(items: &[PlanMismatch]) -> String {
    if items.is_empty() {
        return "\nMismatches: none".to_owned();
    }
    let mut out = format!("\nMismatches: {}", items.len());
    for item in items.iter().take(MAX_MISMATCHES) {
        let _ = write!(out, "\n  - {}", item.line());
    }
    if items.len() > MAX_MISMATCHES {
        let _ = write!(out, "\n  … {} more", items.len() - MAX_MISMATCHES);
    }
    out
}

pub(super) async fn load_evidence(
    service: &PlanImportService,
    project: &Project,
) -> AppResult<Evidence> {
    let files = service.code_map.files(project.id()).await?;
    let paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    let symbols: Vec<String> = files
        .iter()
        .flat_map(|f| f.symbols.iter().map(|s| s.name.clone()))
        .collect();
    let mut subjects = Vec::new();
    for repo in project.repos() {
        subjects.extend(
            service
                .files
                .log_subjects(repo.path(), GIT_SUBJECTS)
                .await?,
        );
    }
    Ok(Evidence::new(paths, symbols, subjects))
}

fn import_status(status: &TaskStatus) -> ImportStatus {
    match status {
        TaskStatus::Todo => ImportStatus::Todo,
        TaskStatus::Done => ImportStatus::Done,
        _ => ImportStatus::InProgress,
    }
}

fn verdict_of(task: &Task, evidence: &Evidence) -> Reconciliation {
    reconcile_spec(
        import_status(task.status()),
        task.title().as_str(),
        &task.spec().description,
        evidence,
    )
}

impl PlanImportService {
    /// Re-checks imported tasks against the code map and git history, updates the nodes'
    /// verdicts (an accepted verdict stays accepted while it does not change) and returns the
    /// mismatches. `scope` is a node id (its subtree) or a phase id; `None` checks everything.
    ///
    /// # Errors
    /// [`AppError::Validation`] for an unreadable scope; storage and git failures.
    pub async fn reconcile(
        &self,
        project: ProjectId,
        scope: Option<&str>,
    ) -> AppResult<Vec<PlanMismatch>> {
        let entity = load_project(&self.plan.deps, project).await?;
        let evidence = load_evidence(self, &entity).await?;
        let nodes = self.plan.plans.nodes(project).await?;
        let phases = self.plan.plans.phases(project).await?;
        let (in_nodes, in_phase) = scope_filter(scope, &nodes, &phases)?;
        let tasks = self.plan.deps.tasks.list_by_project(project).await?;
        let mut per_node: HashMap<PlanNodeId, Vec<Reconciliation>> = HashMap::new();
        let mut out = Vec::new();
        for task in tasks
            .iter()
            .filter(|t| t.import_source().is_some() && *t.status() != TaskStatus::Cancelled)
        {
            let linked = task.nodes().iter().any(|n| in_nodes.contains(n));
            let in_scope_phase = in_phase.is_some_and(|p| task.phase_id() == Some(p));
            if scope.is_some() && !linked && !in_scope_phase {
                continue;
            }
            let verdict = verdict_of(task, &evidence);
            for node in task.nodes() {
                per_node.entry(*node).or_default().push(verdict);
            }
            let accepted = task.nodes().iter().any(|n| {
                nodes.iter().any(|x| {
                    x.id() == *n
                        && x.reconciliation() == Some(verdict)
                        && x.reconciliation_accepted()
                })
            });
            if is_mismatch(verdict)
                && !accepted
                && let Some(source) = task.import_source()
            {
                out.push(PlanMismatch {
                    title: task.title().as_str().to_owned(),
                    source: source.clone(),
                    verdict,
                });
            }
        }
        for node in &nodes {
            let Some(list) = per_node.remove(&node.id()) else {
                continue;
            };
            let worst = worst_verdict(list);
            if worst != node.reconciliation() {
                self.plan
                    .set_reconciliation(project, node.id(), worst, false)
                    .await?;
            }
        }
        Ok(out)
    }
}

/// Node ids of the subtree (or the phase) that `scope` names. `scope` is a full id or an
/// unambiguous prefix of one (at least 4 characters).
fn scope_filter(
    scope: Option<&str>,
    nodes: &[kas_domain::PlanNode],
    phases: &[kas_domain::Phase],
) -> AppResult<(HashSet<PlanNodeId>, Option<PhaseId>)> {
    let Some(text) = scope else {
        return Ok((HashSet::new(), None));
    };
    let text = text.trim().to_lowercase();
    let bad = || AppError::Validation(format!("scope `{text}` is not a node or phase id"));
    if text.len() < 4 {
        return Err(bad());
    }
    let node_hits: Vec<PlanNodeId> = nodes
        .iter()
        .map(kas_domain::PlanNode::id)
        .filter(|id| id.to_string().starts_with(&text))
        .collect();
    let phase_hits: Vec<PhaseId> = phases
        .iter()
        .map(kas_domain::Phase::id)
        .filter(|id| id.to_string().starts_with(&text))
        .collect();
    match (node_hits.as_slice(), phase_hits.as_slice()) {
        ([node], []) => {
            let mut set = HashSet::from([*node]);
            loop {
                let before = set.len();
                for n in nodes {
                    if n.parent().is_some_and(|p| set.contains(&p)) {
                        set.insert(n.id());
                    }
                }
                if set.len() == before {
                    break;
                }
            }
            Ok((set, None))
        }
        ([], [phase]) => Ok((HashSet::new(), Some(*phase))),
        _ => Err(bad()),
    }
}
