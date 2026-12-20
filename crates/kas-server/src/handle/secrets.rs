//! Secret metadata and `.env*` scan/import UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{
    ApiError, CommandOutput, EnvImportItemDto, Outcome, ProjectId, RepoId, SecretId,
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

    pub(super) async fn create_secret(
        &self,
        project: ProjectId,
        name: String,
        description: String,
        scope: SecretScopeDto,
        env: String,
        value: SensitiveString,
    ) -> Outcome {
        let (new, secret_value) =
            match mapping::create_in(&name, description, &scope, &env, value.as_str()) {
                Ok(parts) => parts,
                Err(error) => return Outcome::Failure { error },
            };
        self.with_project_id(project, |id| async move {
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
        let id = match parse_secret(&secret) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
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
    }

    pub(super) async fn delete_secret(&self, secret: SecretId) -> Outcome {
        let id = match parse_secret(&secret) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        super::mapped(
            self.secrets.delete(kas_app::ProjectScope::Owner, id).await,
            |()| CommandOutput::Done,
        )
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

fn parse_secret(secret: &SecretId) -> Result<kas_domain::SecretId, ApiError> {
    mapping::secret_id(secret)
}

fn secret_ok(secret: &kas_domain::Secret) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Secret {
            secret: mapping::secret(secret),
        },
    }
}
