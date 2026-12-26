//! Plan import for the coordinator: read plan files (or an outline), preview, propose one
//! changeset, and re-check statuses later.

use super::import_reconcile::{PlanMismatch, load_evidence, mismatch_lines};
use super::service::PlanService;
use crate::ports::{CodeMapRepo, RepoFiles};
use crate::services::lookup::load_project;
use crate::{AppError, AppResult, ChangesetService};
use kas_domain::{
    ChangeAuthor, ChangeKind, ChangesetId, MAX_IMPORT_FILE_BYTES, Outline, ParseHints, ParsedPlan,
    PlanPathError, Project, ProjectId, RepoPath, check_plan_file_path, format_repo_path,
    outline_to_plan, parse_plan_with, parse_repo_path, reconcile_import_task,
};
use std::sync::Arc;

/// Most plan files one import reads.
pub const MAX_IMPORT_FILES: usize = 50;

/// What the coordinator asks for.
#[derive(Debug, Clone, Default)]
pub struct PlanImportRequest {
    /// Plan files, repo-relative (`repo:path` in multi-repo projects).
    pub files: Vec<String>,
    /// Parse hints for unusual layouts.
    pub hints: ParseHints,
    /// A structure the coordinator built itself; replaces `files` when set.
    pub outline: Option<Outline>,
    /// Preview only: nothing is stored.
    pub dry_run: bool,
}

/// Result of an import call.
#[derive(Debug, Clone)]
pub struct PlanImportOutcome {
    /// Short structural preview with warnings and a mismatch summary.
    pub preview: String,
    /// The changeset that holds the import (`None` on a dry run).
    pub changeset: Option<ChangesetId>,
    /// Items whose status disagrees with the evidence.
    pub mismatches: Vec<PlanMismatch>,
}

/// Imports existing plans and re-checks their statuses.
pub struct PlanImportService {
    pub(super) plan: Arc<PlanService>,
    pub(super) code_map: Arc<dyn CodeMapRepo>,
    pub(super) files: Arc<dyn RepoFiles>,
    changesets: Arc<ChangesetService>,
}

impl PlanImportService {
    /// Builds the service.
    #[must_use]
    pub fn new(
        plan: Arc<PlanService>,
        code_map: Arc<dyn CodeMapRepo>,
        files: Arc<dyn RepoFiles>,
        changesets: Arc<ChangesetService>,
    ) -> Self {
        Self {
            plan,
            code_map,
            files,
            changesets,
        }
    }

    /// Parses (or validates the outline of) an existing plan, reconciles it with the code map
    /// and git history, and unless `dry_run` proposes it as one Safe changeset.
    ///
    /// # Errors
    /// [`AppError::Validation`] for a refused path, a bad outline, or nothing to import;
    /// storage and git failures.
    pub async fn import(
        &self,
        project: ProjectId,
        author: ChangeAuthor,
        request: PlanImportRequest,
    ) -> AppResult<PlanImportOutcome> {
        let entity = load_project(&self.plan.deps, project).await?;
        let (mut plan, source_note) = match &request.outline {
            Some(outline) => (
                outline_to_plan(outline).map_err(|e| AppError::Validation(e.0))?,
                "outline",
            ),
            None => (self.read_and_parse(&entity, &request).await?, "files"),
        };
        if plan.tasks.is_empty() && plan.nodes.is_empty() {
            let mut text = plan.preview();
            text.push_str("\nNothing to import.");
            return Err(AppError::Validation(text));
        }
        let evidence = load_evidence(self, &entity).await?;
        let verdicts: Vec<_> = plan
            .tasks
            .iter()
            .map(|task| reconcile_import_task(task, &evidence))
            .collect();
        let mismatches = PlanMismatch::from_import(&plan, &verdicts);
        let mut preview = plan.preview();
        preview.push_str(&mismatch_lines(&mismatches));
        plan.warnings.clear();
        if request.dry_run {
            return Ok(PlanImportOutcome {
                preview,
                changeset: None,
                mismatches,
            });
        }
        let reason = format!(
            "Import plan from {source_note}: {} phases, {} nodes, {} tasks",
            plan.phases.len(),
            plan.nodes.len(),
            plan.tasks.len()
        );
        let sheet = self
            .changesets
            .propose(
                project,
                author,
                reason,
                vec![ChangeKind::ImportPlan { plan, verdicts }],
            )
            .await?;
        Ok(PlanImportOutcome {
            preview,
            changeset: Some(sheet.id()),
            mismatches,
        })
    }

    async fn read_and_parse(
        &self,
        project: &Project,
        request: &PlanImportRequest,
    ) -> AppResult<ParsedPlan> {
        let mut warnings = Vec::new();
        let mut pairs = Vec::new();
        if request.files.is_empty() {
            return Err(AppError::Validation("give at least one plan file".into()));
        }
        for raw in request.files.iter().take(MAX_IMPORT_FILES) {
            let RepoPath { repo, path } = parse_repo_path(project, raw)?;
            match check_plan_file_path(&path) {
                Ok(_) => {}
                Err(PlanPathError::NotPlanFile) => {
                    warnings.push(format!("{raw}: not a .md/.markdown/.txt file, skipped"));
                    continue;
                }
                Err(err) => return Err(AppError::Validation(format!("{raw}: {err}"))),
            }
            let Some(root) = project.repos().iter().find(|r| r.id() == repo) else {
                continue;
            };
            let limit = u64::try_from(MAX_IMPORT_FILE_BYTES).unwrap_or(u64::MAX);
            match self.files.read(root.path(), &path, limit).await? {
                Some(text) => {
                    pairs.push((format_repo_path(project, &RepoPath { repo, path }), text));
                }
                None => warnings.push(format!(
                    "{raw}: missing, binary or larger than 1 MiB, skipped"
                )),
            }
        }
        if request.files.len() > MAX_IMPORT_FILES {
            warnings.push(format!("only the first {MAX_IMPORT_FILES} files were read"));
        }
        let mut plan = parse_plan_with(&pairs, &request.hints);
        warnings.append(&mut plan.warnings);
        plan.warnings = warnings;
        Ok(plan)
    }
}
