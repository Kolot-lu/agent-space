//! Skill lookup, library roots and list views.

use super::service::ToolingService;
use super::view::SkillView;
use crate::services::lookup::not_found;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Project, ProjectId, Skill, SkillName, SkillSource, Task, TaskId};
use std::path::{Component, Path, PathBuf};

impl ToolingService {
    /// Global skills plus the project's skills, marked.
    ///
    /// # Errors
    /// Foreign or missing project, or storage failures.
    pub async fn list_skills(
        &self,
        scope: ProjectScope,
        project: ProjectId,
    ) -> AppResult<Vec<SkillView>> {
        self.require_project(scope, project).await?;
        let mut views = Vec::new();
        for skill in self.repo.list_skills(None).await? {
            views.push(view_of(&skill));
        }
        for skill in self.repo.list_skills(Some(project)).await? {
            views.push(view_of(&skill));
        }
        views.sort_by(|left, right| {
            left.name
                .cmp(&right.name)
                .then(left.global.cmp(&right.global))
        });
        Ok(views)
    }

    pub(super) async fn visible_skills(&self, project: ProjectId) -> AppResult<Vec<Skill>> {
        let mut skills = self.repo.list_skills(None).await?;
        skills.extend(self.repo.list_skills(Some(project)).await?);
        Ok(skills)
    }

    pub(super) async fn find_skill(
        &self,
        project: ProjectId,
        name: &SkillName,
        project_only: bool,
    ) -> AppResult<Skill> {
        if let Some(skill) = named(&self.repo.list_skills(Some(project)).await?, name) {
            return Ok(skill);
        }
        if !project_only && let Some(skill) = named(&self.repo.list_skills(None).await?, name) {
            return Ok(skill);
        }
        Err(AppError::NotFound {
            entity: "skill",
            id: name.to_string(),
        })
    }

    pub(super) async fn load_task_in(&self, scope: ProjectScope, task: TaskId) -> AppResult<Task> {
        let loaded = not_found("task", task.to_string(), self.deps.tasks.get(task).await?)?;
        if !scope.allows(loaded.project_id()) {
            return Err(AppError::NotFound {
                entity: "task",
                id: task.to_string(),
            });
        }
        Ok(loaded)
    }

    pub(super) fn library_root(&self, project: &Project, global: bool) -> PathBuf {
        if global {
            self.data_dir.join("skills")
        } else {
            project_skills_root(project.root())
        }
    }

    pub(super) fn skill_dir(&self, project: &Project, skill: &Skill) -> PathBuf {
        self.library_root(project, skill.project().is_none())
            .join(skill.name().as_str())
    }

    pub(super) fn resolve_source(
        project: &Project,
        source: &SkillSource,
    ) -> AppResult<SkillSource> {
        match source {
            SkillSource::Repo { path } => Ok(SkillSource::Folder {
                path: repo_skill_path(project.root(), path)?
                    .to_string_lossy()
                    .into_owned(),
            }),
            other => Ok(other.clone()),
        }
    }
}

/// Folder holding a project's skill library: `<project root>/.kas/skills`.
#[must_use]
pub fn project_skills_root(project_root: &std::path::Path) -> PathBuf {
    project_root.join(".kas").join("skills")
}

fn named(skills: &[Skill], name: &SkillName) -> Option<Skill> {
    skills.iter().find(|skill| skill.name() == name).cloned()
}

fn view_of(skill: &Skill) -> SkillView {
    SkillView {
        name: skill.name().clone(),
        description: skill.description().to_owned(),
        roles: skill.roles().clone(),
        enabled: skill.enabled(),
        source: skill.source().clone(),
        global: skill.project().is_none(),
    }
}

fn repo_skill_path(root: &Path, path: &str) -> AppResult<PathBuf> {
    if path.is_empty() {
        return Err(AppError::Validation("repo skill path is empty".into()));
    }
    let candidate = Path::new(path);
    if candidate.is_absolute()
        || candidate
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::Prefix(_)))
    {
        return Err(AppError::Validation(
            "repo skill path must stay inside the project".into(),
        ));
    }
    Ok(root.join(candidate))
}
