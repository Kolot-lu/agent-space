//! Uniqueness, scope and persistence checks shared by the secret use cases.

use super::SecretsService;
use crate::{AppError, AppResult};
use kas_domain::{
    Project, ProjectId, RepoId, Secret, SecretEnv, SecretId, SecretName, SecretScope, SecretValue,
};

impl SecretsService {
    /// Secret metadata that must belong to `project`; others read as not found.
    pub(super) async fn require_project_secret(
        &self,
        project: ProjectId,
        secret: SecretId,
    ) -> AppResult<Secret> {
        let loaded = self.require_secret(secret).await?;
        if loaded.project() != project {
            return Err(AppError::NotFound {
                entity: "secret",
                id: secret.to_string(),
            });
        }
        Ok(loaded)
    }

    pub(super) async fn ensure_unique(
        &self,
        project: ProjectId,
        scope: SecretScope,
        env: &SecretEnv,
        name: &SecretName,
    ) -> AppResult<()> {
        let items = self.secrets().list_by_project(project).await?;
        if items
            .iter()
            .any(|secret| secret.scope() == scope && secret.env() == env && secret.name() == name)
        {
            return Err(AppError::AlreadyExists {
                entity: "secret",
                id: name.to_string(),
            });
        }
        Ok(())
    }

    pub(super) async fn persist_new(&self, secret: &Secret, value: SecretValue) -> AppResult<()> {
        let key = secret.key();
        self.vault(move |store| store.set(&key, value)).await?;
        if let Err(err) = self.secrets().save(secret).await {
            let key = secret.key();
            let _ = self.vault(move |store| store.delete(&key)).await;
            return Err(err);
        }
        Ok(())
    }
}

pub(super) fn require_repo(project: &Project, repo: RepoId) -> AppResult<()> {
    if project.repos().iter().any(|item| item.id() == repo) {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "repo `{repo}` is not part of the project"
        )))
    }
}

pub(super) fn require_scope(project: &Project, scope: SecretScope) -> AppResult<()> {
    match scope {
        SecretScope::Project => Ok(()),
        SecretScope::Repo { repo } => require_repo(project, repo),
    }
}

pub(super) fn matches_filters(
    secret: &Secret,
    repo: Option<RepoId>,
    env: Option<&SecretEnv>,
) -> bool {
    let scope_ok = match (repo, secret.scope()) {
        (None, _) | (Some(_), SecretScope::Project) => true,
        (Some(want), SecretScope::Repo { repo }) => repo == want,
    };
    let env_ok = env.is_none_or(|want| secret.env() == want);
    scope_ok && env_ok
}
