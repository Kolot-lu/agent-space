//! Resolve granted secrets for injection and list the audit trail.

use super::SecretsService;
use super::audit::agent_task;
use crate::services::lookup::not_found;
use crate::{AppError, AppResult};
use kas_domain::{
    Agent, AgentId, AgentWorkspace, Project, ProjectId, Redactor, RepoId, RoleFilter, RoleName,
    Secret, SecretEnv, SecretId, SecretName, SecretScope, SecretUseOutcome, SecretValue,
};
use std::collections::HashSet;
use std::fmt::{self, Debug, Formatter};

const NAME_MIN: usize = 1;
const NAME_MAX: usize = 32;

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

    /// Secret names in request order. Values are omitted.
    #[must_use]
    pub fn names(&self) -> Vec<SecretName> {
        self.0.iter().map(|(name, _)| name.clone()).collect()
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
        if let Some(agent) = agent.as_ref() {
            let denied = denied_without_once(self, &matched, agent);
            if !denied.is_empty() {
                let denied_rows: Vec<Secret> = matched
                    .iter()
                    .filter(|secret| denied.iter().any(|(id, _, _)| *id == secret.id()))
                    .cloned()
                    .collect();
                self.audit_rows(
                    &request,
                    &denied_rows,
                    SecretUseOutcome::WaitingForUser,
                    agent_task(self, agent).await,
                )
                .await?;
                return Ok(SecretOutcome::NotGranted {
                    role: agent.role().clone(),
                    secrets: denied,
                });
            }
        }
        let resolved = self.load_values(&matched)?;
        self.audit_ready(&request, &matched, agent.as_ref()).await?;
        if let Some(caller) = agent.as_ref() {
            self.consume_once_grants(caller.id(), &matched);
        }
        Ok(SecretOutcome::Ready(resolved))
    }

    pub(super) async fn load_request_agent(
        &self,
        agent: Option<AgentId>,
    ) -> AppResult<Option<Agent>> {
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
}

fn denied_without_once(
    service: &SecretsService,
    matched: &[Secret],
    agent: &Agent,
) -> Vec<(SecretId, SecretName, RoleFilter)> {
    denied_secrets(matched, agent.role())
        .into_iter()
        .filter(|(id, _, _)| !service.has_once_grant(agent.id(), *id))
        .collect()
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
        super::checks::require_repo(project, repo)?;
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
