//! Skill settings UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_app::ProjectScope;
use kas_domain::{ProjectId, SkillName};
use kas_protocol::{
    CommandOutput, Outcome, ProjectId as WireProjectId, RoleFilterDto, SkillInputDto, SkillViewDto,
};

impl Handler {
    pub(super) async fn list_skills(&self, project: WireProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.listed_skills(id).await {
                Ok(skills) => Outcome::Success {
                    output: CommandOutput::Skills { skills },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn add_skill(
        &self,
        project: WireProjectId,
        input: SkillInputDto,
        global: bool,
    ) -> Outcome {
        let input = match mapping::skill_input_in(input) {
            Ok(input) => input,
            Err(error) => return Outcome::Failure { error },
        };
        let name = input.name().clone();
        self.with_project_id(project, |id| async move {
            match self
                .tooling
                .add_skill(ProjectScope::Owner, id, input, global)
                .await
            {
                Ok(_) => self.skill_named(id, &name).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn refresh_skill(&self, project: WireProjectId, name: String) -> Outcome {
        self.with_skill_name(project, name, |id, name| async move {
            match self
                .tooling
                .refresh_skill(ProjectScope::Owner, id, &name)
                .await
            {
                Ok(_) => self.skill_named(id, &name).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn remove_skill(&self, project: WireProjectId, name: String) -> Outcome {
        self.with_skill_name(project, name, |id, name| async move {
            super::mapped(
                self.tooling
                    .remove_skill(ProjectScope::Owner, id, &name, false)
                    .await,
                |_| CommandOutput::Done,
            )
        })
        .await
    }

    pub(super) async fn set_skill_roles(
        &self,
        project: WireProjectId,
        name: String,
        roles: RoleFilterDto,
    ) -> Outcome {
        let roles = match mapping::roles_in(roles) {
            Ok(roles) => roles,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_skill_name(project, name, |id, name| async move {
            match self.apply_skill_roles(id, &name, roles).await {
                Ok(()) => self.skill_named(id, &name).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn with_skill_name<F, Fut>(&self, project: WireProjectId, name: String, f: F) -> Outcome
    where
        F: FnOnce(ProjectId, SkillName) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        let name = match mapping::skill_name_in(name) {
            Ok(name) => name,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| f(id, name)).await
    }

    async fn listed_skills(&self, project: ProjectId) -> kas_app::AppResult<Vec<SkillViewDto>> {
        Ok(self
            .tooling
            .list_skills(ProjectScope::Owner, project)
            .await?
            .iter()
            .map(mapping::skill_view)
            .collect())
    }

    async fn skill_named(&self, project: ProjectId, name: &SkillName) -> Outcome {
        match self.listed_skills(project).await {
            Ok(skills) => match skills.into_iter().find(|skill| skill.name == name.as_str()) {
                Some(skill) => Outcome::Success {
                    output: CommandOutput::Skill { skill },
                },
                None => failure(kas_app::AppError::NotFound {
                    entity: "skill",
                    id: name.to_string(),
                }),
            },
            Err(err) => failure(err),
        }
    }

    async fn apply_skill_roles(
        &self,
        project: ProjectId,
        name: &SkillName,
        roles: kas_domain::RoleFilter,
    ) -> kas_app::AppResult<()> {
        let from = self.tooling.stored_skill_roles(project, name).await?;
        self.tooling
            .set_skill_roles(ProjectScope::Owner, project, name, &from, roles)
            .await
            .map(|_| ())
    }
}
