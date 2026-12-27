//! Pure helpers for changeset settings views.

use super::summary::count_statuses;
use super::view_types::{ChangesetBrief, RepoView, SecretNameView, SettingsSection};
use kas_domain::{
    Agent, AgentWorkspace, Changeset, ModelChoice, Project, Repo, RepoId, RoleName, RuleScope,
    Secret, SecretScope,
};

pub(super) fn wants(section: SettingsSection, wanted: SettingsSection) -> bool {
    section == SettingsSection::All || section == wanted
}

pub(super) fn section_repos(project: &Project, section: SettingsSection) -> Option<Vec<RepoView>> {
    wants(section, SettingsSection::Repos).then(|| {
        project
            .repos()
            .iter()
            .map(|repo| RepoView {
                id: repo.id(),
                name: repo.name().as_str().to_owned(),
                path: repo.path().to_path_buf(),
                roles: repo
                    .roles()
                    .iter()
                    .map(|role| role.as_str().to_owned())
                    .collect(),
                primary: project
                    .primary_repo()
                    .is_some_and(|primary| primary.id() == repo.id()),
                readers: repo
                    .readers()
                    .iter()
                    .map(|role| role.as_str().to_owned())
                    .collect(),
                denied: repo
                    .denied()
                    .iter()
                    .map(|role| role.as_str().to_owned())
                    .collect(),
                remote: repo.remote().map(str::to_owned),
            })
            .collect()
    })
}

pub(super) fn collect_roles(
    project: &Project,
    agents: &[Agent],
    overrides: &[(RoleName, ModelChoice)],
) -> Vec<RoleName> {
    let mut roles: Vec<RoleName> = agents.iter().map(|agent| agent.role().clone()).collect();
    roles.extend(overrides.iter().map(|(role, _)| role.clone()));
    for repo in project.repos() {
        roles.extend(repo.roles().iter().cloned());
    }
    roles
}

pub(super) fn agent_repo(agent: &Agent, project: &Project) -> Option<RepoId> {
    match agent.workspace() {
        Some(AgentWorkspace::Worktree { repo, .. }) => return Some(*repo),
        Some(AgentWorkspace::ReadOnly { read_only, .. }) => {
            return read_only.first().map(|item| item.repo);
        }
        _ => {}
    }
    project
        .agent_primary_repo(agent.role())
        .or_else(|| project.primary_repo())
        .map(Repo::id)
}

pub(super) fn secret_views(secrets: Vec<Secret>) -> Vec<SecretNameView> {
    secrets
        .into_iter()
        .map(|secret| SecretNameView {
            name: secret.name().clone(),
            repo: match secret.scope() {
                SecretScope::Project => None,
                SecretScope::Repo { repo } => Some(repo),
            },
            env: secret.env().clone(),
            description: secret.description().to_owned(),
        })
        .collect()
}

pub(super) fn brief(sheet: &Changeset) -> ChangesetBrief {
    let counts = count_statuses(sheet.items());
    ChangesetBrief {
        id: sheet.id(),
        reason: sheet.reason().to_owned(),
        author: sheet.author().clone(),
        created_at: sheet.created_at(),
        applied: counts.applied,
        pending: counts.waiting,
        failed: counts.failed,
    }
}

pub(super) fn scope_rank(scope: &RuleScope) -> u8 {
    match scope {
        RuleScope::Project => 3,
        RuleScope::Role(_) => 2,
        RuleScope::Module(_) => 1,
        RuleScope::Glob(_) => 0,
    }
}
