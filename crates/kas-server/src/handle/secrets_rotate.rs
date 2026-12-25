//! Secret reveal, rotate and restart UI commands. Never exposed over MCP.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{ApiError, CommandOutput, Outcome, ProjectId, SecretId, SensitiveString};

impl Handler {
    pub(super) async fn reveal_secret(&self, secret: SecretId) -> Outcome {
        self.with_secret_id(secret, |id| async move {
            match self.secrets.reveal(kas_app::ProjectScope::Owner, id).await {
                Ok(value) => Outcome::Success {
                    output: CommandOutput::SecretValue {
                        value: SensitiveString::new(value.expose()),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn rotate_secret(&self, secret: SecretId, value: SensitiveString) -> Outcome {
        self.with_secret_id(secret, |id| async move {
            let value = match mapping::update_in(None, Some(&value)) {
                Ok((_, Some(value))) => value,
                Ok((_, None)) => {
                    return Outcome::Failure {
                        error: ApiError {
                            code: kas_protocol::ErrorCode::BadRequest,
                            message: "secret value must not be empty".into(),
                        },
                    };
                }
                Err(error) => return Outcome::Failure { error },
            };
            match self
                .secrets
                .rotate(kas_app::ProjectScope::Owner, id, value)
                .await
            {
                Ok(secret) => {
                    let affected = self
                        .commands
                        .runs_using_secret(secret.project(), secret.name())
                        .into_iter()
                        .map(|run| kas_protocol::CommandId::new(run.id().to_string()))
                        .collect();
                    Outcome::Success {
                        output: CommandOutput::SecretRotated {
                            secret: mapping::secret(&secret),
                            affected_runs: affected,
                        },
                    }
                }
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn restart_commands(
        &self,
        project: ProjectId,
        runs: Vec<kas_protocol::CommandId>,
        secret: SecretId,
    ) -> Outcome {
        let parsed: Result<Vec<kas_domain::CommandId>, _> =
            runs.iter().map(mapping::parse_command_id).collect();
        let ids = match parsed {
            Ok(ids) => ids,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_secret(project, secret, |project_id, secret_id| async move {
            match restart_runs(self, project_id, &ids, secret_id).await {
                Ok(commands) => Outcome::Success {
                    output: CommandOutput::RestartedCommands {
                        commands: commands.iter().map(mapping::command_run).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}

async fn restart_runs(
    handler: &Handler,
    project: kas_domain::ProjectId,
    ids: &[kas_domain::CommandId],
    secret: kas_domain::SecretId,
) -> kas_app::AppResult<Vec<kas_domain::CommandRun>> {
    let meta =
        handler
            .secrets
            .secret_meta(secret)
            .await?
            .ok_or_else(|| kas_app::AppError::NotFound {
                entity: "secret",
                id: secret.to_string(),
            })?;
    let mut out = Vec::new();
    for id in ids {
        let names = handler.commands.launch_secret_names(*id)?;
        let run = handler
            .commands
            .get(kas_app::ProjectScope::Project(project), *id)?;
        let outcome = handler
            .secrets
            .resolve(kas_app::SecretRequest {
                project,
                agent: run.agent(),
                names,
                env: Some(meta.env().clone()),
                repo: match meta.scope() {
                    kas_domain::SecretScope::Repo { repo } => Some(repo),
                    kas_domain::SecretScope::Project => None,
                },
                cwd: Some(std::path::PathBuf::from(run.cwd())),
                command: None,
            })
            .await?;
        let kas_app::SecretOutcome::Ready(secrets) = outcome else {
            return Err(kas_app::AppError::Validation(
                "restart could not resolve secrets".into(),
            ));
        };
        out.push(
            handler
                .commands
                .restart_with_secrets(kas_app::ProjectScope::Project(project), *id, secrets)
                .await?,
        );
    }
    Ok(out)
}
