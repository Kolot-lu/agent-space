//! User mutations and changeset helpers for skills.

use super::service::ToolingService;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{ProjectId, RoleFilter, Skill, SkillId, SkillInput, SkillName};

impl ToolingService {
    /// Imports files, then stores the skill. `global` writes the user library.
    ///
    /// # Errors
    /// Name clash, missing front matter, agent global write, or storage failures.
    pub async fn add_skill(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        input: SkillInput,
        global: bool,
    ) -> AppResult<Skill> {
        let loaded = self.require_project(scope, project).await?;
        reject_global_scope(scope, global)?;
        if self.name_taken(project, input.name(), global).await? {
            return Err(already(input.name()));
        }
        let source = Self::resolve_source(&loaded, input.source())?;
        let imported = self
            .skill_files
            .import(&source, &self.library_root(&loaded, global), input.name())
            .await?;
        let skill = Skill::new(
            SkillId::from_uuid(self.deps.ids.next_uuid()),
            if global { None } else { Some(project) },
            input.clone(),
            imported.description,
            true,
            imported.digest,
        )
        .map_err(AppError::from)?;
        if let Err(err) = self.repo.save_skill(&skill).await {
            let _ = self.skill_files.remove(&imported.dir).await;
            return Err(err);
        }
        self.publish(project);
        Ok(skill)
    }

    /// Re-imports the skill from its stored source and updates the digest.
    ///
    /// # Errors
    /// Missing skill, import failures, or storage failures.
    pub async fn refresh_skill(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        name: &SkillName,
    ) -> AppResult<Skill> {
        let loaded = self.require_project(scope, project).await?;
        let current = self.find_skill(project, name, false).await?;
        reject_global_scope(scope, current.project().is_none())?;
        let source = Self::resolve_source(&loaded, current.source())?;
        let imported = self
            .skill_files
            .import(
                &source,
                &self.library_root(&loaded, current.project().is_none()),
                current.name(),
            )
            .await?;
        let skill = current.refreshed(
            imported.description,
            imported.digest,
            current.source().clone(),
        );
        self.repo.save_skill(&skill).await?;
        self.publish(project);
        Ok(skill)
    }

    /// Deletes files, the row and task attachments.
    ///
    /// # Errors
    /// Missing skill or storage failures.
    pub async fn remove_skill(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        name: &SkillName,
        project_only: bool,
    ) -> AppResult<Skill> {
        let loaded = self.require_project(scope, project).await?;
        let current = self.find_skill(project, name, project_only).await?;
        reject_global_scope(scope, current.project().is_none())?;
        self.detach_from_project(project, current.id()).await?;
        self.skill_files
            .remove(&self.skill_dir(&loaded, &current))
            .await?;
        self.repo.delete_skill(current.id()).await?;
        self.publish(project);
        Ok(current)
    }

    /// Replaces roles when the stored filter still equals `from`.
    ///
    /// # Errors
    /// Missing skill, stale `from`, or storage failures.
    pub async fn set_skill_roles(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        name: &SkillName,
        from: &RoleFilter,
        roles: RoleFilter,
    ) -> AppResult<Skill> {
        self.require_project(scope, project).await?;
        let current = self.find_skill(project, name, true).await?;
        if current.roles() != from {
            return Err(AppError::Validation(
                "stored skill roles no longer match `from`".into(),
            ));
        }
        let skill = current.with_roles(roles).map_err(AppError::from)?;
        self.repo.save_skill(&skill).await?;
        self.publish(project);
        Ok(current)
    }

    /// Roles stored for `name`. Used to fill `SetSkillRoles.from` at propose.
    ///
    /// # Errors
    /// Missing skill or storage failures.
    pub async fn stored_skill_roles(
        &self,
        project: ProjectId,
        name: &SkillName,
    ) -> AppResult<RoleFilter> {
        Ok(self.find_skill(project, name, true).await?.roles().clone())
    }

    /// Writes a previously removed skill and re-imports its files. Used by undo.
    ///
    /// # Errors
    /// Duplicate name, import failures, or storage failures.
    pub async fn restore_skill(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        skill: Skill,
    ) -> AppResult<()> {
        let loaded = self.require_project(scope, project).await?;
        let source = Self::resolve_source(&loaded, skill.source())?;
        self.skill_files
            .import(
                &source,
                &self.library_root(&loaded, skill.project().is_none()),
                skill.name(),
            )
            .await?;
        self.repo.save_skill(&skill).await?;
        self.publish(project);
        Ok(())
    }

    async fn name_taken(
        &self,
        project: ProjectId,
        name: &SkillName,
        global: bool,
    ) -> AppResult<bool> {
        let scope = if global { None } else { Some(project) };
        Ok(self
            .repo
            .list_skills(scope)
            .await?
            .iter()
            .any(|skill| skill.name() == name))
    }

    async fn detach_from_project(&self, project: ProjectId, skill: SkillId) -> AppResult<()> {
        for task in self.deps.tasks.list_by_project(project).await? {
            let mut ids = self.repo.task_skills(task.id()).await?;
            let before = ids.len();
            ids.retain(|id| *id != skill);
            if ids.len() != before {
                self.repo.set_task_skills(task.id(), ids).await?;
            }
        }
        Ok(())
    }
}

fn reject_global_scope(scope: ProjectScope, global: bool) -> AppResult<()> {
    if global && !matches!(scope, ProjectScope::Owner) {
        return Err(AppError::Validation(
            "global skills can be changed only by the user".into(),
        ));
    }
    Ok(())
}

fn already(name: &SkillName) -> AppError {
    AppError::AlreadyExists {
        entity: "skill",
        id: name.to_string(),
    }
}
