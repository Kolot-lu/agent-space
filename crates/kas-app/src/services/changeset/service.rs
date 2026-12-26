//! [`ChangesetService`] propose, approve, reject, retry, undo and reads.

use super::apply::one_line_error;
use super::apply_import::apply_item;
use super::pick::{indices_where, item_at, require_pending};
use super::summary::{count_statuses, summary_line};
use crate::ports::{ChangesetRepo, FeedRepo};
use crate::services::feed::append_feed_line;
use crate::services::lookup::load_project;
use crate::services::{
    AgentService, AutonomyService, MemoryService, RulesService, SecretsService, SettingsService,
    ToolingService,
};
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{
    ChangeAuthor, ChangeClass, ChangeKind, Changeset, ChangesetId, FeedKind, ItemStatus, ProjectId,
};
use std::sync::Arc;

/// Owning services that a changeset item can mutate.
pub struct ChangesetTargets {
    /// Role/model overrides.
    pub settings: Arc<SettingsService>,
    /// Proposed rules.
    pub rules: Arc<RulesService>,
    /// Code-map indexing.
    pub memory: Arc<MemoryService>,
    /// Secret import and delete.
    pub secrets: Arc<SecretsService>,
    /// Autonomy policy.
    pub autonomy: Arc<AutonomyService>,
    /// Agent lookup for [`super::MySettings`].
    pub agents: Arc<AgentService>,
    /// Project MCP servers.
    pub tooling: Arc<ToolingService>,
    /// Plan service for plan imports; filled by compose once the plan service exists.
    pub plan: PlanSlot,
}

/// Late-bound plan service (it is built after the changeset service's other targets).
pub type PlanSlot = Arc<std::sync::OnceLock<Arc<crate::PlanService>>>;

/// Turns proposed settings batches into applied, pending or undone items.
pub struct ChangesetService {
    pub(super) deps: Deps,
    repo: Arc<dyn ChangesetRepo>,
    pub(super) feed: Arc<dyn FeedRepo>,
    pub(super) targets: ChangesetTargets,
}

impl ChangesetService {
    /// Builds the service over shared deps, changeset storage, the feed and owning services.
    #[must_use]
    pub fn new(
        deps: Deps,
        repo: Arc<dyn ChangesetRepo>,
        feed: Arc<dyn FeedRepo>,
        targets: ChangesetTargets,
    ) -> Arc<Self> {
        Arc::new(Self {
            deps,
            repo,
            feed,
            targets,
        })
    }

    /// Binds the plan service that applies and undoes plan imports (once; later calls are ignored).
    pub fn bind_plan(&self, plan: Arc<crate::PlanService>) {
        let _ = self.targets.plan.set(plan);
    }

    /// Classifies `kinds`, applies Safe items (all items when `author` is the user), then saves.
    ///
    /// # Errors
    /// Missing project, invalid reason/items, or storage failures. Item apply errors stay on the item.
    pub async fn propose(
        &self,
        project: ProjectId,
        author: ChangeAuthor,
        reason: String,
        kinds: Vec<ChangeKind>,
    ) -> AppResult<Changeset> {
        load_project(&self.deps, project).await?;
        let kinds =
            super::normalize::normalize_kinds(&self.deps, &self.targets, project, &author, kinds)
                .await?;
        self.open_sheet(project, author, reason, kinds).await
    }

    /// Classifies normalized `kinds`, applies what may apply at once, then saves.
    pub(super) async fn open_sheet(
        &self,
        project: ProjectId,
        author: ChangeAuthor,
        reason: String,
        kinds: Vec<ChangeKind>,
    ) -> AppResult<Changeset> {
        load_project(&self.deps, project).await?;
        let policy = self.targets.autonomy.get(project).await?.policy;
        let mut sheet = Changeset::new(
            ChangesetId::from_uuid(self.deps.ids.next_uuid()),
            project,
            author,
            reason,
            kinds,
            &policy,
            self.deps.clock.now(),
        )?;
        self.apply_selected(&mut sheet, None, true).await?;
        self.persist_announce(&sheet).await?;
        Ok(sheet)
    }

    /// Applies one Pending item, or every Pending item when `index` is `None`. User-only.
    ///
    /// # Errors
    /// Unknown changeset, non-Pending index, or storage failures.
    pub async fn approve(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: Option<u16>,
    ) -> AppResult<Changeset> {
        let mut sheet = self.load_pending(project, id, index).await?;
        self.apply_selected(&mut sheet, index, false).await?;
        self.persist_announce(&sheet).await?;
        Ok(sheet)
    }

    /// Moves a Failed item back to Pending and applies it. User-only.
    ///
    /// # Errors
    /// Unknown changeset, item not Failed, or storage failures.
    pub async fn retry(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: u16,
    ) -> AppResult<Changeset> {
        let mut sheet = self.load_owned(project, id).await?;
        let item = item_at(&sheet, index)?;
        if !matches!(item.status(), ItemStatus::Failed { .. }) {
            return Err(super::pick::not_failed());
        }
        sheet.mark(index, ItemStatus::Pending, None, self.deps.clock.now())?;
        self.apply_one(&mut sheet, index).await?;
        self.persist_announce(&sheet).await?;
        Ok(sheet)
    }

    /// Undoes Applied items that have undo data, newest index first. User-only.
    ///
    /// # Errors
    /// Unknown changeset, or the first undo failure after remaining items are still tried.
    pub async fn undo(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: Option<u16>,
    ) -> AppResult<Changeset> {
        let mut sheet = self.load_owned(project, id).await?;
        let first_error = self.undo_selected(&mut sheet, index).await;
        self.persist_announce(&sheet).await?;
        match first_error {
            Some(err) => Err(err),
            None => Ok(sheet),
        }
    }

    /// Loads a changeset that belongs to `project`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the id is missing or owned by another project.
    pub async fn get(&self, project: ProjectId, id: ChangesetId) -> AppResult<Changeset> {
        self.load_owned(project, id).await
    }

    /// Newest changesets of `project`.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn list(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> AppResult<Vec<Changeset>> {
        load_project(&self.deps, project).await?;
        self.repo.list_by_project(project, open_only, limit).await
    }

    async fn load_owned(&self, project: ProjectId, id: ChangesetId) -> AppResult<Changeset> {
        load_project(&self.deps, project).await?;
        match self.repo.get(id).await? {
            Some(sheet) => {
                ProjectScope::Project(project)
                    .check(sheet)
                    .map_err(|_| AppError::NotFound {
                        entity: "changeset",
                        id: id.to_string(),
                    })
            }
            None => Err(AppError::NotFound {
                entity: "changeset",
                id: id.to_string(),
            }),
        }
    }

    pub(super) async fn load_pending(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: Option<u16>,
    ) -> AppResult<Changeset> {
        let sheet = self.load_owned(project, id).await?;
        require_pending(&sheet, index)?;
        Ok(sheet)
    }

    async fn apply_selected(
        &self,
        sheet: &mut Changeset,
        index: Option<u16>,
        from_propose: bool,
    ) -> AppResult<()> {
        let user = matches!(sheet.author(), ChangeAuthor::User);
        let chosen = indices_where(sheet, index, |item| {
            matches!(item.status(), ItemStatus::Pending)
                && (!from_propose || user || item.class() == ChangeClass::Safe)
        });
        for item_index in chosen {
            self.apply_one(sheet, item_index).await?;
        }
        Ok(())
    }

    async fn apply_one(&self, sheet: &mut Changeset, index: u16) -> AppResult<()> {
        let item = item_at(sheet, index)?;
        let kind = item.kind().clone();
        let outcome = apply_item(
            &self.deps,
            &self.targets,
            sheet.project(),
            sheet.author(),
            &kind,
        )
        .await;
        let now = self.deps.clock.now();
        match outcome {
            Ok(undo) => sheet.mark(index, ItemStatus::Applied, undo, now)?,
            Err(err) => sheet.mark(
                index,
                ItemStatus::Failed {
                    error: one_line_error(&err),
                },
                None,
                now,
            )?,
        }
        Ok(())
    }

    pub(super) async fn persist_announce(&self, sheet: &Changeset) -> AppResult<()> {
        self.repo.save(sheet).await?;
        if sheet
            .items()
            .iter()
            .any(|item| matches!(item.kind(), ChangeKind::ProposeSecret { .. }))
        {
            self.targets.secrets.refresh_redaction(sheet.project());
        }
        let text = summary_line(sheet.reason(), count_statuses(sheet.items()));
        let author = match sheet.author() {
            ChangeAuthor::Agent { agent } => Some(*agent),
            ChangeAuthor::User | ChangeAuthor::Client { .. } | ChangeAuthor::System => None,
        };
        append_feed_line(
            &self.deps,
            self.feed.as_ref(),
            sheet.project(),
            FeedKind::Status,
            author,
            &text,
            true,
        )
        .await?;
        self.deps.bus.publish(AppEvent::ChangesetChanged {
            project: sheet.project(),
            changeset: sheet.id(),
        });
        Ok(())
    }
}
