//! Secret metadata and `.env*` scan/import UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{
    ApiError, CommandOutput, EnvImportItemDto, Outcome, ProjectId, RepoId, RoleFilterDto, SecretId,
    SecretScopeDto, SensitiveString,
};

impl Handler {
    pub(super) async fn list_secrets(
        &self,
        project: ProjectId,
        repo: Option<RepoId>,
        env: Option<String>,
    ) -> Outcome {
        let repo = match repo.as_ref().map(mapping::parse_repo_id).transpose() {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let env = match mapping::opt_env(env.as_deref()) {
            Ok(env) => env,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| async move {
            match self.secrets.list(id, repo, env).await {
                Ok(secrets) => Outcome::Success {
                    output: CommandOutput::Secrets {
                        secrets: secrets.iter().map(mapping::secret).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn create_secret(&self, call: CreateSecretCall) -> Outcome {
        let (new, secret_value) = match mapping::create_in(
            &call.name,
            call.description,
            &call.scope,
            &call.env,
            call.value.as_str(),
            call.roles,
        ) {
            Ok(parts) => parts,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(call.project, |id| async move {
            match self.secrets.create(id, new, secret_value).await {
                Ok(secret) => secret_ok(&secret),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn update_secret(
        &self,
        secret: SecretId,
        description: Option<String>,
        value: Option<SensitiveString>,
    ) -> Outcome {
        self.with_secret_id(secret, |id| async move {
            let (description, value) = match mapping::update_in(description, value.as_ref()) {
                Ok(parts) => parts,
                Err(error) => return Outcome::Failure { error },
            };
            match self
                .secrets
                .update(kas_app::ProjectScope::Owner, id, description, value)
                .await
            {
                Ok(secret) => secret_ok(&secret),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn delete_secret(&self, secret: SecretId) -> Outcome {
        self.with_secret_id(secret, |id| async move {
            super::mapped(
                self.secrets.delete(kas_app::ProjectScope::Owner, id).await,
                |()| CommandOutput::Done,
            )
        })
        .await
    }

    pub(super) async fn scan_env_files(&self, project: ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.secrets.scan_env(id).await {
                Ok(findings) => Outcome::Success {
                    output: CommandOutput::EnvFindings {
                        findings: findings.iter().map(mapping::finding).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn import_env(&self, call: ImportEnvCall) -> Outcome {
        let request = match mapping::import_in(
            &call.repo,
            call.relative,
            &call.env,
            &call.items,
            call.overwrite,
            call.delete_source,
        ) {
            Ok(request) => request,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(call.project, |id| async move {
            match self.secrets.import_env(id, request).await {
                Ok(result) if result.failure_summary().is_some() => failure(
                    kas_app::AppError::Validation(result.failure_summary().unwrap_or_default()),
                ),
                Ok(result) => {
                    let (imported, skipped_existing, source_deleted) = mapping::imported(&result);
                    Outcome::Success {
                        output: CommandOutput::EnvImported {
                            imported,
                            skipped_existing,
                            deleted_source: source_deleted,
                        },
                    }
                }
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn list_secret_uses(
        &self,
        project: ProjectId,
        limit: u32,
        secret: Option<SecretId>,
        agent: Option<kas_protocol::AgentId>,
    ) -> Outcome {
        let secret = match secret.as_ref().map(parse_secret).transpose() {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let agent = match agent.as_ref().map(mapping::parse_agent_id).transpose() {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| async move {
            match self
                .secrets
                .list_uses_filtered(
                    kas_app::ProjectScope::Project(id),
                    limit as usize,
                    secret,
                    agent,
                )
                .await
            {
                Ok(uses) => match map_uses(self, &uses).await {
                    Ok(rows) => Outcome::Success {
                        output: CommandOutput::SecretUses { uses: rows },
                    },
                    Err(err) => failure(err),
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn set_secret_roles(&self, secret: SecretId, roles: RoleFilterDto) -> Outcome {
        self.with_secret_id(secret, |id| async move {
            let roles = match mapping::roles_in(roles) {
                Ok(roles) => roles,
                Err(error) => return Outcome::Failure { error },
            };
            match self
                .secrets
                .set_roles(kas_app::ProjectScope::Owner, id, roles)
                .await
            {
                Ok(secret) => secret_ok(&secret),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn with_project_secret<F, Fut>(
        &self,
        project: ProjectId,
        secret: SecretId,
        f: F,
    ) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId, kas_domain::SecretId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        self.with_secret_id(secret, |secret_id| async move {
            self.with_project_id(project, |project_id| f(project_id, secret_id))
                .await
        })
        .await
    }

    pub(super) async fn with_secret_id<F, Fut>(&self, secret: SecretId, f: F) -> Outcome
    where
        F: FnOnce(kas_domain::SecretId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        match parse_secret(&secret) {
            Ok(id) => f(id).await,
            Err(error) => Outcome::Failure { error },
        }
    }
}

async fn map_uses(
    handler: &Handler,
    uses: &[kas_domain::SecretUse],
) -> kas_app::AppResult<Vec<kas_protocol::SecretUseDto>> {
    let mut rows = Vec::with_capacity(uses.len());
    for used in uses {
        let secret_name = handler
            .secrets
            .secret_meta(used.secret())
            .await?
            .map_or_default(|secret| secret.name().as_str().to_owned());
        let agent_name = match used.agent() {
            Some(agent) => handler
                .deps
                .agents
                .get(agent)
                .await?
                .map(|item| item.name().as_str().to_owned()),
            None => None,
        };
        rows.push(mapping::secret_use(used, secret_name, agent_name));
    }
    Ok(rows)
}

pub(super) fn parse_secret(secret: &SecretId) -> Result<kas_domain::SecretId, ApiError> {
    mapping::secret_id(secret)
}

fn secret_ok(secret: &kas_domain::Secret) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Secret {
            secret: mapping::secret(secret),
        },
    }
}

/// Wire fields for [`Handler::create_secret`].
pub(super) struct CreateSecretCall {
    pub(super) project: ProjectId,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) scope: SecretScopeDto,
    pub(super) env: String,
    pub(super) value: SensitiveString,
    pub(super) roles: Option<RoleFilterDto>,
}

/// Wire fields for [`Handler::import_env`].
pub(super) struct ImportEnvCall {
    pub(super) project: ProjectId,
    pub(super) repo: RepoId,
    pub(super) relative: String,
    pub(super) env: String,
    pub(super) items: Vec<EnvImportItemDto>,
    pub(super) overwrite: bool,
    pub(super) delete_source: bool,
}
