//! GitHub / GitLab integration UI commands.

use super::{Handler, done, failure};
use crate::mapping;
use kas_app::AppResult;
use kas_domain::ProjectId;
use kas_protocol::{CommandOutput, ForgeSettingsDto, Outcome};

impl Handler {
    pub(super) async fn get_forge(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move { self.forge_output(id).await })
            .await
    }

    pub(super) async fn set_forge(
        &self,
        project: kas_protocol::ProjectId,
        settings: ForgeSettingsDto,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            let settings = match mapping::settings_in(&settings) {
                Ok(settings) => settings,
                Err(error) => return Outcome::Failure { error },
            };
            if let Err(err) = self.forge.set_settings(id, settings).await {
                return failure(err);
            }
            self.forge_output(id).await
        })
        .await
    }

    pub(super) async fn verify_forge(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            super::mapped(self.forge.verify(id).await, |account| {
                CommandOutput::ForgeAccount {
                    account: mapping::forge_account(account),
                }
            })
        })
        .await
    }

    pub(super) async fn disconnect_forge(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            if let Err(err) = self.forge.disconnect(id).await {
                return failure(err);
            }
            self.forge_output(id).await
        })
        .await
    }

    pub(super) async fn sync_forge_now(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.forge.sync_now(id).await {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn forge_output(&self, id: ProjectId) -> Outcome {
        super::mapped(self.forge_view(id).await, |view| CommandOutput::Forge {
            view,
        })
    }

    async fn forge_view(&self, id: ProjectId) -> AppResult<kas_protocol::ForgeViewDto> {
        let project = self.projects.get(id).await?;
        let slugs = self.forge.repo_slugs(id).await?;
        let links = self.forge.links(id).await?;
        Ok(mapping::forge_view(&project, &slugs, &links))
    }
}
