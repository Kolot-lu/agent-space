//! `.env*` scan and import. Values come from the file, never from the caller.

use super::SecretsService;
use super::checks::{require_repo, require_scope};
use super::types::{EnvFinding, EnvImport, EnvImportItem, EnvImportResult, EnvKey, NewSecret};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    Project, ProjectId, Repo, RepoId, Secret, SecretEnv, SecretName, SecretScope, SecretValue,
    env_label_for_file, is_example_env_file,
};
use std::collections::HashMap;
use std::path::Path;

impl SecretsService {
    /// Discovers `.env*` files. Findings carry key names only.
    ///
    /// # Errors
    /// Returns not-found or filesystem failures.
    pub async fn scan_env(&self, project: ProjectId) -> AppResult<Vec<EnvFinding>> {
        let loaded = self.require_project(project).await?;
        let existing = self.secrets().list_by_project(project).await?;
        let mut findings = Vec::new();
        for repo in loaded.repos() {
            findings.extend(self.scan_repo(repo, &existing).await?);
        }
        Ok(findings)
    }

    /// Imports selected keys from a re-read file.
    ///
    /// # Errors
    /// Returns validation when the file is an example or tracked delete is requested,
    /// or not-found / storage failures.
    pub async fn import_env(
        &self,
        project: ProjectId,
        request: EnvImport,
    ) -> AppResult<EnvImportResult> {
        let loaded = self.require_project(project).await?;
        let repo = find_repo(&loaded, request.repo)?;
        refuse_example(&request.relative)?;
        let parsed = self
            .env_files()
            .read(repo.path(), &request.relative)
            .await?;
        let values = last_values(&parsed.pairs);
        let mut result = EnvImportResult {
            imported: Vec::new(),
            skipped_existing: Vec::new(),
            deleted_source: false,
        };
        for item in &request.items {
            self.import_one(&loaded, repo.id(), &request, item, &values, &mut result)
                .await?;
        }
        if request.delete_source {
            self.env_files()
                .delete(repo.path(), &request.relative)
                .await?;
            result.deleted_source = true;
        }
        if !result.imported.is_empty() {
            self.publish(project);
        }
        Ok(result)
    }

    async fn scan_repo(&self, repo: &Repo, existing: &[Secret]) -> AppResult<Vec<EnvFinding>> {
        let files = self.env_files().find(repo.path()).await?;
        let mut findings = Vec::new();
        for file in files {
            let Some(env) = env_from_relative(&file.relative) else {
                continue;
            };
            let parsed = self.env_files().read(repo.path(), &file.relative).await?;
            let keys = parsed
                .pairs
                .iter()
                .map(|(name, _)| EnvKey {
                    name: name.clone(),
                    valid_name: SecretName::new(name.clone()).is_ok(),
                    imported: is_imported(existing, repo.id(), &env, name),
                })
                .collect();
            findings.push(EnvFinding {
                repo: repo.id(),
                relative: file.relative,
                env,
                tracked: file.tracked,
                example: file.example,
                keys,
                skipped_lines: parsed.skipped_lines,
            });
        }
        Ok(findings)
    }

    async fn import_one(
        &self,
        project: &Project,
        repo: RepoId,
        request: &EnvImport,
        item: &EnvImportItem,
        values: &HashMap<String, SecretValue>,
        result: &mut EnvImportResult,
    ) -> AppResult<()> {
        require_scope(project, SecretScope::Repo { repo })?;
        let Some(value) = values.get(item.name.as_str()).cloned() else {
            return Err(AppError::Validation(format!(
                "env file has no value for `{}`",
                item.name
            )));
        };
        if let Some(existing) = self
            .find_existing(project.id(), repo, &request.env, &item.name)
            .await?
        {
            if request.overwrite {
                self.update(
                    ProjectScope::Project(project.id()),
                    existing.id(),
                    Some(item.description.clone()),
                    Some(value),
                )
                .await?;
                self.set_source(existing.id(), source_path(project, repo, &request.relative))
                    .await?;
                result.imported.push(item.name.clone());
            } else {
                result.skipped_existing.push(item.name.clone());
            }
            return Ok(());
        }
        let created = self
            .create(
                project.id(),
                NewSecret {
                    name: item.name.clone(),
                    description: item.description.clone(),
                    scope: SecretScope::Repo { repo },
                    env: request.env.clone(),
                    roles: None,
                },
                value,
            )
            .await?;
        self.set_source(created.id(), source_path(project, repo, &request.relative))
            .await?;
        result.imported.push(created.name().clone());
        Ok(())
    }

    async fn find_existing(
        &self,
        project: ProjectId,
        repo: RepoId,
        env: &SecretEnv,
        name: &SecretName,
    ) -> AppResult<Option<Secret>> {
        Ok(self
            .secrets()
            .list_by_project(project)
            .await?
            .into_iter()
            .find(|secret| {
                secret.name() == name
                    && secret.env() == env
                    && secret.scope() == SecretScope::Repo { repo }
            }))
    }
}

fn source_path(project: &Project, repo: RepoId, relative: &Path) -> String {
    let name = project
        .repos()
        .iter()
        .find(|item| item.id() == repo)
        .map_or("repo", |item| item.name().as_str());
    format!("{name}/{}", relative.display())
}

fn find_repo(project: &Project, repo: RepoId) -> AppResult<&Repo> {
    require_repo(project, repo)?;
    project
        .repos()
        .iter()
        .find(|item| item.id() == repo)
        .ok_or_else(|| AppError::Validation(format!("repo `{repo}` is not part of the project")))
}

fn refuse_example(relative: &Path) -> AppResult<()> {
    let name = relative
        .file_name()
        .and_then(|part| part.to_str())
        .unwrap_or("");
    if is_example_env_file(name) {
        Err(AppError::Validation(
            "example env files cannot be imported".into(),
        ))
    } else {
        Ok(())
    }
}

fn env_from_relative(relative: &Path) -> Option<SecretEnv> {
    let name = relative.file_name()?.to_str()?;
    SecretEnv::new(env_label_for_file(name)).ok()
}

fn last_values(pairs: &[(String, SecretValue)]) -> HashMap<String, SecretValue> {
    let mut map = HashMap::new();
    for (key, value) in pairs {
        map.insert(key.clone(), value.clone());
    }
    map
}

/// True when `existing` already holds `name` for `repo` and `env`.
pub(crate) fn is_imported(existing: &[Secret], repo: RepoId, env: &SecretEnv, name: &str) -> bool {
    existing.iter().any(|secret| {
        secret.name().as_str() == name
            && secret.env() == env
            && secret.scope() == SecretScope::Repo { repo }
    })
}
