//! Shared entity builders for store integration tests.

#![allow(dead_code)]
#![allow(clippy::expect_used)]

use kas_domain::{ProjectId, RoleName, Task, TaskId, TaskSpec, TaskTitle};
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
