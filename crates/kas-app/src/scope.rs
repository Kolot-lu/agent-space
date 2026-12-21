//! Project isolation guard used by application services.

use crate::services::RuleView;
use crate::{AppError, AppResult};
use kas_domain::{
    Agent, Attachment, Changeset, CommandRun, McpServerConfig, MemoryRecord, Message, Phase,
    PlanNode, ProjectId, Question, Repo, Report, Secret, Task,
};

/// Who is asking, as far as project isolation is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectScope {
    /// The owner (UI token): every project.
    Owner,
    /// An agent or external client bound to one project.
    Project(ProjectId),
}

impl ProjectScope {
    /// Whether `project` is visible to this caller.
    #[must_use]
    pub fn allows(self, project: ProjectId) -> bool {
        match self {
            Self::Owner => true,
            Self::Project(id) => id == project,
        }
    }

    /// Returns the entity when allowed, else [`AppError::NotFound`] with [`Scoped::ENTITY`].
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the entity belongs to another project.
    pub fn check<T: Scoped>(self, entity: T) -> AppResult<T> {
        self.check_ref(&entity)?;
        Ok(entity)
    }

    /// Same check as [`Self::check`] for a borrowed entity.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the entity belongs to another project.
    pub fn check_ref<T: Scoped>(self, entity: &T) -> AppResult<()> {
        if self.allows(entity.scope_project()) {
            Ok(())
        } else {
            Err(AppError::NotFound {
                entity: T::ENTITY,
                id: entity.scope_id(),
            })
        }
    }

    /// The project to use for a write or a list: `Project(p)` → `p`; `Owner` → `fallback`.
    #[must_use]
    pub fn project_or(self, fallback: ProjectId) -> ProjectId {
        match self {
            Self::Project(project) => project,
            Self::Owner => fallback,
        }
    }
}

/// An entity that belongs to exactly one project.
pub trait Scoped {
    /// Label used in [`AppError::NotFound`] (same label the service already uses today).
    const ENTITY: &'static str;

    /// Project this entity belongs to.
    fn scope_project(&self) -> ProjectId;

    /// String form of the entity id used in [`AppError::NotFound`].
    fn scope_id(&self) -> String;
}

macro_rules! scoped {
    ($ty:ty, $entity:expr, $project:ident, $id:ident) => {
        impl Scoped for $ty {
            const ENTITY: &'static str = $entity;

            fn scope_project(&self) -> ProjectId {
                self.$project()
            }

            fn scope_id(&self) -> String {
                self.$id().to_string()
            }
        }
    };
}

scoped!(Agent, "agent", project_id, id);
scoped!(Task, "task", project_id, id);
scoped!(Message, "message", project_id, id);
scoped!(Question, "question", project, id);
scoped!(Secret, "secret", project, id);
scoped!(Attachment, "attachment", project, id);
scoped!(MemoryRecord, "memory record", project, id);
scoped!(Changeset, "changeset", project, id);
scoped!(McpServerConfig, "mcp server", project, id);
scoped!(PlanNode, "plan_node", project, id);
scoped!(Phase, "phase", project, id);
scoped!(Report, "report", project, id);
scoped!(CommandRun, "command", project, id);
scoped!(Repo, "repo", project_id, id);

impl Scoped for RuleView {
    const ENTITY: &'static str = "rule";

    fn scope_project(&self) -> ProjectId {
        self.record.project()
    }

    fn scope_id(&self) -> String {
        self.record.id().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{ProjectScope, Scoped};
    use crate::AppError;
    use kas_domain::{
        Agent, AgentId, AgentKind, AgentName, ModelChoice, ModelId, PermissionMode, ProjectId,
        ProviderId, RoleName,
    };
    use uuid::Uuid;

    fn project(n: u128) -> ProjectId {
        ProjectId::from_uuid(Uuid::from_u128(n))
    }

    fn sample_agent(project_id: ProjectId) -> Agent {
        Agent::new(
            AgentId::from_uuid(Uuid::from_u128(9)),
            project_id,
            AgentName::new("worker").unwrap(),
            RoleName::new("core").unwrap(),
            AgentKind::Worker,
            ModelChoice {
                provider: ProviderId::new("claude").unwrap(),
                model: ModelId::new("opus").unwrap(),
                reasoning_effort: None,
            },
            PermissionMode::Manual,
        )
    }

    #[test]
    fn check_accepts_own_project_and_owner() {
        let own = project(1);
        let agent = sample_agent(own);
        let scoped = ProjectScope::Project(own).check(agent.clone()).unwrap();
        assert_eq!(scoped.id(), agent.id());
        ProjectScope::Owner.check_ref(&agent).unwrap();
        assert!(ProjectScope::Project(own).allows(own));
        assert_eq!(ProjectScope::Project(own).project_or(project(2)), own);
        assert_eq!(ProjectScope::Owner.project_or(project(2)), project(2));
    }

    #[test]
    fn check_hides_foreign_entity_as_not_found() {
        let agent = sample_agent(project(1));
        let err = ProjectScope::Project(project(2))
            .check(agent.clone())
            .unwrap_err();
        assert!(matches!(
            err,
            AppError::NotFound {
                entity: "agent",
                id
            } if id == agent.id().to_string()
        ));
        assert_eq!(Agent::ENTITY, "agent");
        assert!(!ProjectScope::Project(project(2)).allows(project(1)));
    }
}
