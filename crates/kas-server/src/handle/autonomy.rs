//! Autonomy get/set/pause/resume UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_app::AutonomyService;
use kas_protocol::{AutonomyPolicy, CommandOutput, Outcome, ProjectId};
use std::future::Future;
use std::sync::Arc;

impl Handler {
    pub(super) async fn get_autonomy(&self, project: ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.autonomy.get(id).await {
                Ok(snapshot) => {
                    let (policy, state, tokens_used, minutes_used) = mapping::autonomy(&snapshot);
                    Outcome::Success {
                        output: CommandOutput::Autonomy {
                            policy,
                            state,
                            tokens_used,
                            minutes_used,
                        },
                    }
                }
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn set_autonomy_policy(
        &self,
        project: ProjectId,
        policy: AutonomyPolicy,
    ) -> Outcome {
        let policy = match mapping::policy_in(&policy) {
            Ok(policy) => policy,
            Err(error) => return Outcome::Failure { error },
        };
        self.autonomy_write(project, move |autonomy, id| async move {
            let stored = autonomy.get(id).await?.policy.reviewer().clone();
            autonomy.set_policy(id, policy.with_reviewer(stored)).await
        })
        .await
    }

    pub(super) async fn pause_autonomy(&self, project: ProjectId) -> Outcome {
        self.autonomy_write(
            project,
            |autonomy, id| async move { autonomy.pause(id).await },
        )
        .await
    }

    pub(super) async fn resume_autonomy(&self, project: ProjectId) -> Outcome {
        self.autonomy_write(
            project,
            |autonomy, id| async move { autonomy.resume(id).await },
        )
        .await
    }

    async fn autonomy_write<F, Fut>(&self, project: ProjectId, write: F) -> Outcome
    where
        F: FnOnce(Arc<AutonomyService>, kas_domain::ProjectId) -> Fut,
        Fut: Future<Output = kas_app::AppResult<()>>,
    {
        let autonomy = Arc::clone(&self.autonomy);
        self.with_project_id(project, move |id| async move {
            match write(autonomy, id).await {
                Ok(()) => Outcome::Success {
                    output: CommandOutput::Done,
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}
