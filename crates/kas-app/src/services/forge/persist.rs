//! The only place a forge link is written and announced.

use super::service::ForgeService;
use crate::{AppEvent, AppResult};
use kas_domain::{
    CiState, ForgeLink, ForgeLinkId, ForgeLinkKind, NewForgeLink, PrState, ProjectId, RepoId,
    TaskId,
};

impl ForgeService {
    /// Inserts or updates `link` and publishes [`AppEvent::ForgeChanged`].
    pub(super) async fn save_link(&self, link: &ForgeLink) -> AppResult<()> {
        if self.links.get(link.id()).await?.is_some() {
            self.links.update(link).await?;
        } else {
            self.links.insert(link).await?;
        }
        self.deps.bus.publish(AppEvent::ForgeChanged(link.clone()));
        Ok(())
    }

    /// Saves a fresh open link with no CI state, no block and no cursor.
    pub(super) async fn create_link(
        &self,
        project: ProjectId,
        seed: LinkSeed,
    ) -> AppResult<ForgeLink> {
        let link = ForgeLink::new(NewForgeLink {
            id: ForgeLinkId::from_uuid(self.deps.ids.next_uuid()),
            project,
            task: seed.task,
            repo: seed.repo,
            kind: seed.kind,
            number: seed.number,
            url: seed.url,
            state: PrState::Open,
            ci: CiState::None,
            blocked: None,
            synced_at: self.deps.clock.now(),
            cursor: None,
        })?;
        self.save_link(&link).await?;
        Ok(link)
    }

    /// Points a pull-request link at a new head; CI state and block are reset.
    pub(super) async fn retarget_pr(
        &self,
        link: &ForgeLink,
        branch: &str,
        head_sha: &str,
    ) -> AppResult<ForgeLink> {
        let kind = ForgeLinkKind::PullRequest {
            branch: branch.to_owned(),
            head_sha: head_sha.to_owned(),
        };
        self.update_link(link, |fields| {
            fields.kind = kind;
            fields.ci = CiState::None;
            fields.blocked = None;
        })
        .await
    }

    /// Applies `change` to a copy of `link` and saves it with a fresh sync time.
    ///
    /// Nothing is written or announced when the change leaves the link as it was.
    pub(super) async fn update_link(
        &self,
        link: &ForgeLink,
        change: impl FnOnce(&mut NewForgeLink),
    ) -> AppResult<ForgeLink> {
        let mut fields = fields_of(link);
        change(&mut fields);
        if ForgeLink::new(fields.clone())? == *link {
            return Ok(link.clone());
        }
        fields.synced_at = self.deps.clock.now();
        let updated = ForgeLink::new(fields)?;
        self.save_link(&updated).await?;
        Ok(updated)
    }
}

/// What a new link needs beyond the defaults.
pub(super) struct LinkSeed {
    pub(super) task: TaskId,
    pub(super) repo: RepoId,
    pub(super) kind: ForgeLinkKind,
    pub(super) number: u64,
    pub(super) url: String,
}

/// Editable copy of a stored link.
pub(super) fn fields_of(link: &ForgeLink) -> NewForgeLink {
    NewForgeLink {
        id: link.id(),
        project: link.project(),
        task: link.task(),
        repo: link.repo(),
        kind: link.kind().clone(),
        number: link.number(),
        url: link.url().to_owned(),
        state: link.state(),
        ci: link.ci().clone(),
        blocked: link.blocked().map(str::to_owned),
        synced_at: link.synced_at(),
        cursor: link.cursor().map(str::to_owned),
    }
}
