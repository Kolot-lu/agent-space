//! Launch snapshot kept so a rotated secret can restart the same command.

use super::CommandService;
use super::types::RunCommandRequest;
use crate::services::secrets::ResolvedSecrets;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{CommandId, CommandRun, CommandStatus, Killer, ProjectId, SecretName, WaitMode};
use std::path::PathBuf;

/// Env and secret names captured at [`CommandService::run`]. Values are not stored.
#[derive(Clone)]
pub(super) struct LaunchKeep {
    pub env: Vec<(String, String)>,
    pub secret_names: Vec<SecretName>,
    pub wait: WaitMode,
}

impl CommandService {
    /// Secret names captured when `id` was started.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the run is unknown, or validation when it has no snapshot.
    pub fn launch_secret_names(&self, id: CommandId) -> AppResult<Vec<SecretName>> {
        let state = self.lock_state();
        let _ = state.get_run(id)?;
        state
            .launches
            .get(&id)
            .map(|keep| keep.secret_names.clone())
            .ok_or_else(|| AppError::Validation("this command cannot be restarted".into()))
    }

    /// Unfinished runs of `project` that resolved `name`.
    #[must_use]
    pub fn runs_using_secret(&self, project: ProjectId, name: &SecretName) -> Vec<CommandRun> {
        let state = self.lock_state();
        state
            .runs
            .values()
            .filter(|run| run.project() == project && !run.status().is_finished())
            .filter(|run| {
                state
                    .launches
                    .get(&run.id())
                    .is_some_and(|keep| keep.secret_names.iter().any(|item| item == name))
            })
            .cloned()
            .collect()
    }

    /// Kills or cancels `id`, then starts the same argv/cwd/env with freshly resolved secrets.
    ///
    /// # Errors
    /// Missing run or launch snapshot, or failures from kill/cancel/run.
    pub async fn restart_with_secrets(
        &self,
        scope: ProjectScope,
        id: CommandId,
        secrets: ResolvedSecrets,
    ) -> AppResult<CommandRun> {
        let (run, keep) = {
            let state = self.lock_state();
            let run = scope.check(state.get_run(id)?.clone())?;
            let keep =
                state.launches.get(&id).cloned().ok_or_else(|| {
                    AppError::Validation("this command cannot be restarted".into())
                })?;
            (run, keep)
        };
        if matches!(run.status(), CommandStatus::Running { .. }) {
            self.kill(
                scope,
                id,
                Killer::User,
                "restart after secret rotate".into(),
            )
            .await?;
            self.wait_finished(id).await?;
        } else if !run.status().is_finished() {
            self.cancel(scope, id, Killer::User)?;
        }
        self.run(RunCommandRequest {
            project: run.project(),
            agent: run.agent(),
            argv: run.argv().to_vec(),
            cwd: Some(PathBuf::from(run.cwd())),
            class: Some(run.class()),
            wait: keep.wait,
            env: keep.env,
            secrets,
            task: run.task(),
            description: run.description().map(str::to_owned),
        })
        .await
    }
}
