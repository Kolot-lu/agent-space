//! Behaviour suite for [`TaskRepo`].

use crate::ports::{IdGen, TaskRepo};
use crate::testing::SequentialIdGen;
use crate::testing::suites::helpers::{assert_not_found, todo_task};
use kas_domain::{ProjectId, TaskId};

/// Runs the generic [`TaskRepo`] checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(repo: &dyn TaskRepo) {
    let ids = SequentialIdGen::new();
    let project = ProjectId::from_uuid(ids.next_uuid());
    let missing = TaskId::from_uuid(ids.next_uuid());

    assert!(matches!(repo.get(missing).await, Ok(None)));
    assert_not_found(&repo.delete(missing).await, "task");

    let id_a = TaskId::from_uuid(ids.next_uuid());
    let id_b = TaskId::from_uuid(ids.next_uuid());
    let Some(task_a) = todo_task(id_a, project, "First") else {
        return;
    };
    let Some(task_b) = todo_task(id_b, project, "Second") else {
        return;
    };

    assert!(repo.save(&task_b).await.is_ok());
    assert!(repo.save(&task_a).await.is_ok());

    let listed = repo.list_by_project(project).await;
    assert!(listed.is_ok());
    if let Ok(tasks) = listed {
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].id(), id_a);
        assert_eq!(tasks[1].id(), id_b);
    }

    let mut updated = task_a.clone();
    updated.set_summary(Some("done".into()));
    assert!(repo.save(&updated).await.is_ok());
    let round_trip = repo.get(id_a).await;
    assert!(matches!(
        round_trip,
        Ok(Some(ref task)) if task.summary() == Some("done")
    ));

    assert!(repo.delete(id_a).await.is_ok());
    assert!(matches!(repo.get(id_a).await, Ok(None)));
}
