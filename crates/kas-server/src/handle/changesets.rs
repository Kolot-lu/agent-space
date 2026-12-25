//! UI commands for settings changesets, onboarding and the settings read model.

use super::{Handler, failure};
use crate::mapping;
use kas_app::AppResult;
use kas_domain::{ChangeAuthor, Changeset};
use kas_protocol::{
    ChangeKindDto, ChangesetId, CommandOutput, Outcome, ProjectId, SettingsSectionDto,
};
use std::future::Future;
use std::sync::Arc;

impl Handler {
    pub(super) async fn list_changesets(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.changesets.list(id, open_only, limit).await {
                Ok(rows) => Outcome::Success {
                    output: CommandOutput::Changesets {
                        changesets: rows.iter().map(mapping::changeset).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_changeset(&self, project: ProjectId, id: ChangesetId) -> Outcome {
        self.with_owned_changeset(project, id, |project, id| async move {
            match self.changesets.get(project, id).await {
                Ok(sheet) => changeset_ok(&sheet),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn propose_changes(
        &self,
        project: ProjectId,
        reason: String,
        items: Vec<ChangeKindDto>,
    ) -> Outcome {
        let kinds = match mapping::kinds_in(items) {
            Ok(kinds) => kinds,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| async move {
            match self
                .changesets
                .propose(id, ChangeAuthor::User, reason, kinds)
                .await
            {
                Ok(sheet) => changeset_ok(&sheet),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn approve_change(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: Option<u16>,
    ) -> Outcome {
        self.review_change(project, id, index, ReviewAction::Approve)
            .await
    }

    pub(super) async fn reject_change(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: Option<u16>,
    ) -> Outcome {
        self.review_change(project, id, index, ReviewAction::Reject)
            .await
    }

    pub(super) async fn retry_change(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: u16,
    ) -> Outcome {
        let service = Arc::clone(&self.changesets);
        self.mutate_owned(project, id, move |project, id| async move {
            service.retry(project, id, index).await
        })
        .await
    }

    pub(super) async fn undo_change(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: Option<u16>,
    ) -> Outcome {
        self.review_change(project, id, index, ReviewAction::Undo)
            .await
    }

    async fn review_change(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: Option<u16>,
        action: ReviewAction,
    ) -> Outcome {
        let service = Arc::clone(&self.changesets);
        self.mutate_owned(project, id, move |project, id| async move {
            match action {
                ReviewAction::Approve => service.approve(project, id, index).await,
                ReviewAction::Reject => service.reject(project, id, index).await,
                ReviewAction::Undo => service.undo(project, id, index).await,
            }
        })
        .await
    }

    pub(super) async fn onboard_project(&self, project: ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.onboarding.onboard(id, ChangeAuthor::User).await {
                Ok(done) => Outcome::Success {
                    output: CommandOutput::Onboarding {
                        findings: mapping::findings(done.id, &done.findings),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_onboarding_findings(
        &self,
        project: ProjectId,
        id: ChangesetId,
    ) -> Outcome {
        self.with_owned_changeset(project, id, |project, id| async move {
            match self.onboarding.findings(project, id).await {
                Ok(rows) => Outcome::Success {
                    output: CommandOutput::OnboardingFindings {
                        findings: mapping::findings(id, &rows),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_onboarding_status(&self, project: ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.onboarding.last_run(id).await {
                Ok(last) => Outcome::Success {
                    output: CommandOutput::OnboardingStatus {
                        last: last.as_ref().map(mapping::onboarding_run),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_project_settings(
        &self,
        project: ProjectId,
        section: Option<SettingsSectionDto>,
    ) -> Outcome {
        let section = mapping::section_in(section);
        self.with_project_id(project, |id| async move {
            match self.changesets.settings_view(id, section).await {
                Ok(view) => Outcome::Success {
                    output: CommandOutput::ProjectSettings {
                        settings: mapping::settings_view(&view),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn mutate_owned<F, Fut>(&self, project: ProjectId, id: ChangesetId, apply: F) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId, kas_domain::ChangesetId) -> Fut,
        Fut: Future<Output = AppResult<Changeset>>,
    {
        self.with_owned_changeset(project, id, |project, id| async move {
            match apply(project, id).await {
                Ok(sheet) => changeset_ok(&sheet),
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn with_owned_changeset<F, Fut>(
        &self,
        project: ProjectId,
        id: ChangesetId,
        f: F,
    ) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId, kas_domain::ChangesetId) -> Fut,
        Fut: Future<Output = Outcome>,
    {
        let parsed = match mapping::parse_changeset_id(&id) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |project| f(project, parsed))
            .await
    }
}

#[derive(Clone, Copy)]
enum ReviewAction {
    Approve,
    Reject,
    Undo,
}

fn changeset_ok(sheet: &Changeset) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Changeset {
            changeset: mapping::changeset(sheet),
        },
    }
}
