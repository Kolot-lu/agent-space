//! Shared entity builders for store integration tests.

#![allow(dead_code)]
#![allow(clippy::expect_used)]

use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, PermissionMode, Project, ProjectId, ProjectName,
    RoleName, Task, TaskId, TaskSpec, TaskTitle,
};
use uuid::Uuid;

/// Builds a todo task with a fixed `core` role.
pub(crate) fn sample_task(n: u128, project: ProjectId, title: &str) -> Task {
    Task::new(
        TaskId::from_uuid(Uuid::from_u128(n)),
        project,
        TaskTitle::new(title).expect("title"),
        TaskSpec::default(),
        RoleName::new("core").expect("role"),
    )
}

/// Builds a manual-permission `core` worker named `name`.
pub(crate) fn sample_worker(id: AgentId, project: ProjectId, name: &str) -> Agent {
    Agent::new(
        id,
        project,
        AgentName::new(name).expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        kas_app::testing::sample_model(),
        PermissionMode::Manual,
    )
}

/// Builds project `Alpha` rooted at an absolute path named `root`.
pub(crate) fn sample_project(id: ProjectId, root: &str) -> Project {
    let mut project = Project::new(
        id,
        ProjectName::new("Alpha").expect("name"),
        time::OffsetDateTime::UNIX_EPOCH,
    );
    project
        .set_root(kas_domain::test_support::abs_path(root))
        .expect("root");
    project
}
