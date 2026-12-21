//! Task attachments, launch listing and assigned skill text.

use super::service::ToolingService;
use super::view::LaunchSkillRef;
use crate::ports::SkillText;
use crate::services::lookup::not_found;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{AgentId, ProjectId, RoleName, Skill, SkillId, SkillName, TaskId, TaskStatus};
use std::collections::HashSet;

impl ToolingService {
    /// Appends `skill` to the task list when it is not already attached.
    ///
    /// # Errors
    /// Foreign task, missing skill, or storage failures.
    pub async fn attach_skill(
        &self,
        scope: ProjectScope,
        task: TaskId,
        skill: &SkillName,
    ) -> AppResult<Vec<SkillId>> {
        let loaded = self.load_task_in(scope, task).await?;
        let found = self.find_skill(loaded.project_id(), skill, false).await?;
        let mut ids = self.repo.task_skills(task).await?;
        let previous = ids.clone();
        if !ids.contains(&found.id()) {
            ids.push(found.id());
            self.repo.set_task_skills(task, ids).await?;
            self.publish(loaded.project_id());
        }
        Ok(previous)
    }

    /// Restores a task's skill list. Used by undo.
    ///
    /// # Errors
    /// Foreign task or storage failures.
    pub async fn restore_task_skills(
        &self,
        scope: ProjectScope,
        task: TaskId,
        skills: Vec<SkillId>,
    ) -> AppResult<()> {
        let loaded = self.load_task_in(scope, task).await?;
        self.repo.set_task_skills(task, skills).await?;
        self.publish(loaded.project_id());
        Ok(())
    }

    /// Skills attached to `task`.
    ///
    /// # Errors
    /// Foreign or missing task, or storage failures.
    pub async fn task_skills(&self, scope: ProjectScope, task: TaskId) -> AppResult<Vec<Skill>> {
        let loaded = self.load_task_in(scope, task).await?;
        self.skills_by_ids(loaded.project_id(), &self.repo.task_skills(task).await?)
            .await
    }

    /// Enabled role skills union enabled task skills, without duplicates.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn skills_for_launch(
        &self,
        project: ProjectId,
        role: &RoleName,
        task: TaskId,
    ) -> AppResult<Vec<LaunchSkillRef>> {
        let loaded = crate::services::lookup::load_project(&self.deps, project).await?;
        let mut chosen = self.role_skills(project, role).await?;
        let mut seen: HashSet<_> = chosen.iter().map(Skill::id).collect();
        for skill in self
            .skills_by_ids(project, &self.repo.task_skills(task).await?)
            .await?
        {
            if skill.enabled() && seen.insert(skill.id()) {
                chosen.push(skill);
            }
        }
        Ok(refs_of(&loaded, self, chosen))
    }

    /// Enabled skills whose role filter matches `role`.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn skills_for_role(
        &self,
        project: ProjectId,
        role: &RoleName,
    ) -> AppResult<Vec<LaunchSkillRef>> {
        let loaded = crate::services::lookup::load_project(&self.deps, project).await?;
        Ok(refs_of(
            &loaded,
            self,
            self.role_skills(project, role).await?,
        ))
    }

    async fn role_skills(&self, project: ProjectId, role: &RoleName) -> AppResult<Vec<Skill>> {
        let mut chosen = Vec::new();
        let mut seen = HashSet::new();
        for skill in self.visible_skills(project).await? {
            if skill.enabled() && skill.roles().matches(role) && seen.insert(skill.id()) {
                chosen.push(skill);
            }
        }
        Ok(chosen)
    }

    /// Skill text for a skill assigned to the agent's role or current task.
    ///
    /// # Errors
    /// The same [`AppError::NotFound`] when the skill is missing or not assigned.
    pub async fn get_skill(
        &self,
        scope: ProjectScope,
        agent: AgentId,
        name: &SkillName,
    ) -> AppResult<SkillText> {
        let loaded_agent = not_found(
            "agent",
            agent.to_string(),
            self.deps.agents.get(agent).await?,
        )?;
        if !scope.allows(loaded_agent.project_id()) {
            return Err(missing(name));
        }
        let project = loaded_agent.project_id();
        let assigned = self
            .assigned_names(project, loaded_agent.role(), agent)
            .await?;
        if !assigned.contains(name) {
            return Err(missing(name));
        }
        let skill = self
            .find_skill(project, name, false)
            .await
            .map_err(|_| missing(name))?;
        let owner = crate::services::lookup::load_project(&self.deps, project).await?;
        self.skill_files.read(&self.skill_dir(&owner, &skill)).await
    }

    async fn assigned_names(
        &self,
        project: ProjectId,
        role: &RoleName,
        agent: AgentId,
    ) -> AppResult<HashSet<SkillName>> {
        let mut names = HashSet::new();
        for skill in self.visible_skills(project).await? {
            if skill.enabled() && skill.roles().matches(role) {
                names.insert(skill.name().clone());
            }
        }
        for task in self.deps.tasks.list_by_project(project).await? {
            if task.assignee() == Some(agent) && matches!(task.status(), TaskStatus::InProgress) {
                for skill in self
                    .skills_by_ids(project, &self.repo.task_skills(task.id()).await?)
                    .await?
                {
                    names.insert(skill.name().clone());
                }
            }
        }
        Ok(names)
    }

    async fn skills_by_ids(&self, project: ProjectId, ids: &[SkillId]) -> AppResult<Vec<Skill>> {
        let visible = self.visible_skills(project).await?;
        Ok(ids
            .iter()
            .filter_map(|id| visible.iter().find(|skill| skill.id() == *id).cloned())
            .collect())
    }
}

fn missing(name: &SkillName) -> AppError {
    AppError::NotFound {
        entity: "skill",
        id: name.to_string(),
    }
}

fn refs_of(
    project: &kas_domain::Project,
    service: &ToolingService,
    chosen: Vec<Skill>,
) -> Vec<LaunchSkillRef> {
    chosen
        .into_iter()
        .map(|skill| LaunchSkillRef {
            dir: service.skill_dir(project, &skill),
            name: skill.name().clone(),
            description: skill.description().to_owned(),
        })
        .collect()
}
