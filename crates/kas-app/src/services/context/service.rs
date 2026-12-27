//! [`ContextService`]: loads a task and returns a budgeted [`ContextPack`].

use super::sections::Candidates;
use crate::ports::{ContextSnapshotRepo, PlanRepo, QuestionRepo, ReportRepo};
use crate::services::lookup::not_found;
use crate::services::{
    MailboxService, MemoryService, RulesService, SecretsService, ToolingService,
};
use crate::{AppResult, Deps, ProjectScope};
use kas_domain::{ContextPack, TaskId, fit_pack};
use std::sync::{Arc, Mutex};

/// Default token budget when the caller passes [`None`].
const DEFAULT_BUDGET: u32 = 4000;
/// Smallest budget `build` will pass to `fit_pack`.
const MIN_BUDGET: u32 = 500;
/// Largest budget `build` will pass to `fit_pack`.
const MAX_BUDGET: u32 = 32_000;

/// Assembles a task context pack from memory views and the mailbox.
pub struct ContextService {
    pub(super) deps: Deps,
    pub(super) memory: Arc<MemoryService>,
    pub(super) plans: Option<Arc<dyn PlanRepo>>,
    pub(super) rules: Option<Arc<RulesService>>,
    pub(super) snapshots: Option<Arc<dyn ContextSnapshotRepo>>,
    pub(super) mailbox: Option<Arc<MailboxService>>,
    pub(super) reports: Option<Arc<dyn ReportRepo>>,
    pub(super) questions: Option<Arc<dyn QuestionRepo>>,
    pub(super) tooling: Mutex<Option<Arc<ToolingService>>>,
    pub(super) secrets: Mutex<Option<Arc<SecretsService>>>,
}

impl ContextService {
    /// Builds the service over shared deps and the process-wide memory service.
    #[must_use]
    pub fn new(deps: Deps, memory: Arc<MemoryService>) -> Self {
        Self {
            deps,
            memory,
            plans: None,
            rules: None,
            snapshots: None,
            mailbox: None,
            reports: None,
            questions: None,
            tooling: Mutex::new(None),
            secrets: Mutex::new(None),
        }
    }

    /// Binds skill listings for packs built after this call.
    pub fn bind_tooling(&self, tooling: Arc<ToolingService>) {
        *crate::services::lock(&self.tooling) = Some(tooling);
    }

    pub(super) fn tooling(&self) -> Option<Arc<ToolingService>> {
        crate::services::lock(&self.tooling).clone()
    }

    /// Binds secret metadata so packs can mention `kas exec` when the role may use a secret.
    pub fn bind_secrets(&self, secrets: Arc<SecretsService>) {
        *crate::services::lock(&self.secrets) = Some(secrets);
    }

    pub(super) fn secrets(&self) -> Option<Arc<SecretsService>> {
        crate::services::lock(&self.secrets).clone()
    }

    /// Adds plan context (task nodes and phase goal) to packs built by this service.
    #[must_use]
    pub fn with_plans(mut self, plans: Arc<dyn PlanRepo>) -> Self {
        self.plans = Some(plans);
        self
    }

    /// Fills the Rules pack section from matching active project rules.
    #[must_use]
    pub fn with_rules(mut self, rules: Arc<RulesService>) -> Self {
        self.rules = Some(rules);
        self
    }

    /// Stores delivered packs so [`Self::at_start`] can return them.
    #[must_use]
    pub fn with_snapshots(mut self, repo: Arc<dyn ContextSnapshotRepo>) -> Self {
        self.snapshots = Some(repo);
        self
    }

    /// Sends the assignment Note through `mailbox`.
    #[must_use]
    pub fn with_mailbox(mut self, mailbox: Arc<MailboxService>) -> Self {
        self.mailbox = Some(mailbox);
        self
    }

    /// Reads recent report summaries for [`Self::state_block`].
    #[must_use]
    pub fn with_reports(mut self, reports: Arc<dyn ReportRepo>) -> Self {
        self.reports = Some(reports);
        self
    }

    /// Reads the agent's open questions for [`Self::state_block`].
    #[must_use]
    pub fn with_questions(mut self, questions: Arc<dyn QuestionRepo>) -> Self {
        self.questions = Some(questions);
        self
    }

    /// Assembles a budgeted context pack for `task`.
    ///
    /// `budget` defaults to 4000 and is clamped to `500..=32000`. Search failures inside the
    /// pack become notes; a missing task is [`crate::AppError::NotFound`].
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the task is missing, or port failures while
    /// loading the task, summaries, code map, records or messages.
    pub async fn build(
        &self,
        scope: ProjectScope,
        task: TaskId,
        budget: Option<u32>,
    ) -> AppResult<ContextPack> {
        let loaded = scope.check(not_found(
            "task",
            task.to_string(),
            self.deps.tasks.get(task).await?,
        )?)?;
        let budget = clamp_budget(budget);
        let Candidates { sections, notes } = self.candidates(&loaded, budget).await?;
        let mut pack = fit_pack(task, budget, sections, self.deps.clock.now());
        pack.notes.extend(notes);
        Ok(pack)
    }
}

fn clamp_budget(budget: Option<u32>) -> u32 {
    budget
        .unwrap_or(DEFAULT_BUDGET)
        .clamp(MIN_BUDGET, MAX_BUDGET)
}
