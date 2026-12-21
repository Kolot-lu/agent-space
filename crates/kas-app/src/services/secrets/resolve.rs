//! Resolve granted secrets for injection and list the audit trail.

use super::SecretsService;
use crate::services::lookup::not_found;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    Agent, AgentId, AgentWorkspace, Project, ProjectId, Redactor, RepoId, RoleFilter, RoleName,
    Secret, SecretEnv, SecretId, SecretName, SecretScope, SecretUse, SecretUseId, SecretValue,
};
use std::collections::HashSet;
use std::fmt::{self, Debug, Formatter};

const NAME_MIN: usize = 1;
const NAME_MAX: usize = 32;
const COMMAND_MAX_CHARS: usize = 300;

/// Request to resolve secret values for one command or UI action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretRequest {
    /// Owning project.
    pub project: ProjectId,
    /// Calling agent. `None` means the user started this from the UI.
    pub agent: Option<AgentId>,
    /// Secret names to resolve. Must be unique and between 1 and 32.
    pub names: Vec<SecretName>,
    /// Environment label. `None` uses [`SecretEnv::default_env`].
    pub env: Option<SecretEnv>,
    /// Repo used for lookup. `None` uses the agent's workspace repo when it has one.
    pub repo: Option<RepoId>,
    /// Command line stored on the audit row. Truncated to 300 characters.
    pub command: Option<String>,
}

/// Resolved names and values. [`Debug`] prints names only.
#[derive(Clone, Default)]
pub struct ResolvedSecrets(Vec<(SecretName, SecretValue)>);

impl ResolvedSecrets {
    /// Empty set. Used when a command runs without secrets.
    #[must_use]
    pub fn empty() -> Self {
        Self(Vec::new())
    }

    /// Names and values in request order.
    pub fn iter(&self) -> impl Iterator<Item = (&SecretName, &SecretValue)> {
        self.0.iter().map(|(name, value)| (name, value))
    }

    /// Redactor built from these values.
    #[must_use]
    pub fn redactor(&self) -> Redactor {
        Redactor::new(self.iter())
    }
}

impl Debug for ResolvedSecrets {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.0.iter().map(|(name, _)| name.as_str()).collect();
        formatter
            .debug_tuple("ResolvedSecrets")
            .field(&names)
            .finish()
    }
}

/// Outcome of [`SecretsService::resolve`].
#[derive(Debug, Clone)]
pub enum SecretOutcome {
    /// Every requested secret was granted and loaded.
    Ready(ResolvedSecrets),
    /// Some names are not granted to the agent's role. Nothing was resolved or audited.
    NotGranted {
        /// Role that was refused.
        role: RoleName,
        /// Secrets that need a grant: id, name and current filter.
        secrets: Vec<(SecretId, SecretName, RoleFilter)>,
    },
}

impl SecretsService {
    /// Looks up, grants, loads and audits the requested secrets.
    ///
    /// # Errors
    /// Validation, not-found, missing vault values, or storage failures.
    pub async fn resolve(&self, request: SecretRequest) -> AppResult<SecretOutcome> {
        validate_names(&request.names)?;
        let loaded = self.require_project(request.project).await?;
        let env = request.env.clone().unwrap_or_else(SecretEnv::default_env);
        let agent = self.load_request_agent(request.agent).await?;
        let repo = resolve_repo(&loaded, request.repo, agent.as_ref())?;
        let listed = self.secrets().list_by_project(request.project).await?;
        let mut matched = Vec::with_capacity(request.names.len());
        for name in &request.names {
            matched.push(lookup_secret(&listed, name, &env, repo)?);
        }
        if let Some(role) = agent.as_ref().map(|item| item.role().clone()) {
            let denied = denied_secrets(&matched, &role);
            if !denied.is_empty() {
                return Ok(SecretOutcome::NotGranted {
                    role,
                    secrets: denied,
                });
            }
        }
        let resolved = self.load_values(&matched)?;
        self.audit_ready(&request, &matched).await?;
        Ok(SecretOutcome::Ready(resolved))
    }

    /// Newest injection rows of the scoped project.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn list_uses(&self, scope: ProjectScope, limit: usize) -> AppResult<Vec<SecretUse>> {
        let ProjectScope::Project(project) = scope else {
            return Err(AppError::Validation(
                "list_uses needs a project scope".into(),
            ));
        };
        self.require_project(project).await?;
        self.secrets().list_uses(project, limit).await
    }

    async fn load_request_agent(&self, agent: Option<AgentId>) -> AppResult<Option<Agent>> {
        let Some(id) = agent else {
            return Ok(None);
        };
        not_found("agent", id.to_string(), self.deps.agents.get(id).await?).map(Some)
    }

    fn load_values(&self, matched: &[Secret]) -> AppResult<ResolvedSecrets> {
        let mut pairs = Vec::with_capacity(matched.len());
        for secret in matched {
            let Some(value) = self.store.get(&secret.key())? else {
                return Err(AppError::NotFound {
                    entity: "secret value",
                    id: format!("value for secret {}", secret.name()),
                });
            };
            pairs.push((secret.name().clone(), value));
        }
        Ok(ResolvedSecrets(pairs))
    }

    async fn audit_ready(&self, request: &SecretRequest, matched: &[Secret]) -> AppResult<()> {
        let command = request.command.as_deref().map(truncate_command);
        let now = self.deps.clock.now();
        for secret in matched {
            let used = SecretUse::new(
                SecretUseId::from_uuid(self.deps.ids.next_uuid()),
                secret.id(),
                request.project,
                request.agent,
                command.clone(),
                now,
            )
            .map_err(AppError::from)?;
            self.secrets().record_use(&used).await?;
            self.deps.bus.publish(crate::AppEvent::SecretUsed {
                project: request.project,
                secret: secret.id(),
            });
        }
        Ok(())
    }
}

fn validate_names(names: &[SecretName]) -> AppResult<()> {
    if names.len() < NAME_MIN || names.len() > NAME_MAX {
        return Err(AppError::Validation(format!(
            "secrets must contain {NAME_MIN}..={NAME_MAX} names"
        )));
    }
    let mut seen = HashSet::new();
    for name in names {
        if !seen.insert(name.as_str()) {
            return Err(AppError::Validation(format!(
                "duplicate secret name {}",
                name.as_str()
            )));
        }
    }
    Ok(())
}

fn resolve_repo(
    project: &Project,
    requested: Option<RepoId>,
    agent: Option<&Agent>,
) -> AppResult<Option<RepoId>> {
    if let Some(repo) = requested {
        super::service::require_repo(project, repo)?;
        return Ok(Some(repo));
    }
    Ok(agent.and_then(|item| match item.workspace() {
        Some(AgentWorkspace::Worktree { repo, .. }) => Some(*repo),
        Some(AgentWorkspace::InPlace { .. }) | None => None,
    }))
}

fn lookup_secret(
    listed: &[Secret],
    name: &SecretName,
    env: &SecretEnv,
    repo: Option<RepoId>,
) -> AppResult<Secret> {
    let matches: Vec<&Secret> = listed
        .iter()
        .filter(|secret| secret.name() == name && secret.env() == env)
        .collect();
    if let Some(repo_id) = repo
        && let Some(found) = matches
            .iter()
            .copied()
            .find(|secret| secret.scope() == SecretScope::Repo { repo: repo_id })
    {
        return Ok(found.clone());
    }
    if let Some(found) = matches
        .iter()
        .copied()
        .find(|secret| secret.scope() == SecretScope::Project)
    {
        return Ok(found.clone());
    }
    let repo_matches: Vec<&Secret> = matches
        .iter()
        .copied()
        .filter(|secret| matches!(secret.scope(), SecretScope::Repo { .. }))
        .collect();
    if repo.is_none() && repo_matches.len() > 1 {
        return Err(AppError::Validation(format!(
            "secret {name} exists for several repos; pass repo"
        )));
    }
    if repo.is_none()
        && let Some(found) = repo_matches.first()
    {
        return Ok((*found).clone());
    }
    Err(AppError::NotFound {
        entity: "secret",
        id: format!("{name} [{env}]"),
    })
}

fn denied_secrets(matched: &[Secret], role: &RoleName) -> Vec<(SecretId, SecretName, RoleFilter)> {
    matched
        .iter()
        .filter(|secret| !secret.roles().matches(role))
        .map(|secret| (secret.id(), secret.name().clone(), secret.roles().clone()))
        .collect()
}

fn truncate_command(command: &str) -> String {
    command.chars().take(COMMAND_MAX_CHARS).collect()
}
