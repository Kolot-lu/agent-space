//! Read-only project settings and per-agent settings.

use super::service::ChangesetService;
use super::summary::count_statuses;
use super::view_types::{
    ChangesetBrief, MySettings, ProjectSettingsView, RepoView, RoleModelSource, RoleModelView,
    RuleCounts, SecretNameView, SettingsSection,
};
use crate::AppResult;
use crate::services::lookup::load_project;
use crate::services::rules::RuleFilter;
use kas_domain::{
    Agent, AgentId, AgentKind, AgentWorkspace, Changeset, ModelChoice, Project, ProjectId,
    RecordStatus, Repo, RepoId, RoleName, RuleScope, RuleTarget, Secret, SecretScope, rule_applies,
};

impl ChangesetService {
    /// Reads the requested settings section. Unknown projects return [`crate::AppError::NotFound`].
    ///
    /// # Errors
    /// Missing project or storage failures. This call never writes.
    pub async fn settings_view(
        &self,
        project: ProjectId,
        section: SettingsSection,
    ) -> AppResult<ProjectSettingsView> {
        let loaded = load_project(&self.deps, project).await?;
        Ok(ProjectSettingsView {
            roles: self.section_roles(&loaded, section).await?,
            autonomy: self.section_autonomy(project, section).await?,
            rules: self.section_rules(project, section).await?,
            secrets: self.section_secrets(project, section).await?,
            repos: section_repos(&loaded, section),
            open_changesets: self.section_changesets(project, section).await?,
        })
    }

    /// Reads the role model, applying rules and visible secret names for `agent`.
    ///
    /// # Errors
    /// Missing agent or project, or storage failures. This call never writes.
    pub async fn my_settings(&self, agent: AgentId) -> AppResult<MySettings> {
        let loaded_agent = crate::services::lookup::not_found(
            "agent",
            agent.to_string(),
            self.deps.agents.get(agent).await?,
        )?;
        let project = loaded_agent.project_id();
        let loaded = load_project(&self.deps, project).await?;
        let repo = agent_repo(&loaded_agent, &loaded);
        Ok(MySettings {
            role: Some(loaded_agent.role().clone()),
            model: Some(self.role_model(&loaded_agent)),
            rules: self.agent_rule_titles(project, &loaded_agent).await?,
            secrets: secret_views(
                self.targets
                    .secrets
                    .list(project, repo, None)
                    .await?
                    .into_iter()
                    .filter(|secret| repo.is_some() || secret.scope() == SecretScope::Project)
                    .collect(),
            ),
        })
    }

    async fn section_roles(
        &self,
        project: &Project,
        section: SettingsSection,
    ) -> AppResult<Option<Vec<RoleModelView>>> {
        if !wants(section, SettingsSection::Roles) {
            return Ok(None);
        }
        let agents = self.deps.agents.list_by_project(project.id()).await?;
        let mut roles = collect_roles(
            project,
            &agents,
            &self.targets.settings.role_overrides(project.id()),
        );
        roles.sort();
        roles.dedup();
        Ok(Some(
            roles
                .into_iter()
                .map(|role| self.role_view(project.id(), &agents, role))
                .collect(),
        ))
    }

    async fn section_autonomy(
        &self,
        project: ProjectId,
        section: SettingsSection,
    ) -> AppResult<Option<crate::services::AutonomySnapshot>> {
        if !wants(section, SettingsSection::Autonomy) {
            return Ok(None);
        }
        Ok(Some(self.targets.autonomy.get(project).await?))
    }

    async fn section_rules(
        &self,
        project: ProjectId,
        section: SettingsSection,
    ) -> AppResult<Option<RuleCounts>> {
        if !wants(section, SettingsSection::Rules) {
            return Ok(None);
        }
        let views = self
            .targets
            .rules
            .list(
                project,
                RuleFilter {
                    statuses: vec![RecordStatus::Active, RecordStatus::Proposed],
                    tag: None,
                    scope: None,
                },
            )
            .await?;
        let mut counts = RuleCounts {
            active: 0,
            proposed: 0,
        };
        for view in views {
            match view.record.status() {
                RecordStatus::Active => counts.active = counts.active.saturating_add(1),
                RecordStatus::Proposed => counts.proposed = counts.proposed.saturating_add(1),
                RecordStatus::Superseded | RecordStatus::Retired => {}
            }
        }
        Ok(Some(counts))
    }

    async fn section_secrets(
        &self,
        project: ProjectId,
        section: SettingsSection,
    ) -> AppResult<Option<Vec<SecretNameView>>> {
        if !wants(section, SettingsSection::Secrets) {
            return Ok(None);
        }
        Ok(Some(secret_views(
            self.targets.secrets.list(project, None, None).await?,
        )))
    }

    async fn section_changesets(
        &self,
        project: ProjectId,
        section: SettingsSection,
    ) -> AppResult<Option<Vec<ChangesetBrief>>> {
        if !wants(section, SettingsSection::Changesets) {
            return Ok(None);
        }
        let sheets = self.list(project, true, 20).await?;
        Ok(Some(sheets.iter().map(brief).collect()))
    }

    async fn agent_rule_titles(&self, project: ProjectId, agent: &Agent) -> AppResult<Vec<String>> {
        let target = RuleTarget {
            role: Some(agent.role().clone()),
            nodes: Vec::new(),
            files: Vec::new(),
        };
        let mut views = self
            .targets
            .rules
            .list(
                project,
                RuleFilter {
                    statuses: vec![RecordStatus::Active],
                    tag: None,
                    scope: None,
                },
            )
            .await?;
        views.retain(|view| rule_applies(view.meta.scope(), &target));
        views.sort_by_key(|view| {
            (
                scope_rank(view.meta.scope()),
                std::cmp::Reverse(view.record.created_at()),
            )
        });
        Ok(views
            .into_iter()
            .map(|view| view.record.title().to_owned())
            .collect())
    }

    fn role_view(&self, project: ProjectId, agents: &[Agent], role: RoleName) -> RoleModelView {
        if let Some(choice) = self.targets.settings.role_override(project, &role) {
            return RoleModelView {
                role,
                choice: Some(choice),
                source: RoleModelSource::Override,
            };
        }
        let coordinator = agents
            .iter()
            .any(|agent| agent.role() == &role && agent.kind() == AgentKind::Coordinator);
        RoleModelView {
            choice: Some(
                self.targets
                    .settings
                    .resolve(coordinator, project, &role, None),
            ),
            role,
            source: RoleModelSource::Default,
        }
    }

    fn role_model(&self, agent: &Agent) -> ModelChoice {
        self.targets.settings.resolve(
            agent.kind() == AgentKind::Coordinator,
            agent.project_id(),
            agent.role(),
            None,
        )
    }
}

fn wants(section: SettingsSection, wanted: SettingsSection) -> bool {
    section == SettingsSection::All || section == wanted
}

fn section_repos(project: &Project, section: SettingsSection) -> Option<Vec<RepoView>> {
    wants(section, SettingsSection::Repos).then(|| {
        project
            .repos()
            .iter()
            .map(|repo| RepoView {
                id: repo.id(),
                name: repo.name().as_str().to_owned(),
                path: repo.path().to_path_buf(),
            })
            .collect()
    })
}

fn collect_roles(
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

fn agent_repo(agent: &Agent, project: &Project) -> Option<RepoId> {
    if let Some(AgentWorkspace::Worktree { repo, .. }) = agent.workspace() {
        return Some(*repo);
    }
    project
        .repos()
        .iter()
        .find(|repo| repo.roles().iter().any(|role| role == agent.role()))
        .or_else(|| project.repos().first())
        .map(Repo::id)
}

fn secret_views(secrets: Vec<Secret>) -> Vec<SecretNameView> {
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

fn brief(sheet: &Changeset) -> ChangesetBrief {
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

fn scope_rank(scope: &RuleScope) -> u8 {
    match scope {
        RuleScope::Project => 3,
        RuleScope::Role(_) => 2,
        RuleScope::Module(_) => 1,
        RuleScope::Glob(_) => 0,
    }
}
