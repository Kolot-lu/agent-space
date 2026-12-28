//! Task plan fields round-trip, including payloads written before those keys existed.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{ProjectRepo, TaskRepo};
use kas_domain::test_support::abs_path;
use kas_domain::{
    Estimate, PlanNodeId, Project, ProjectId, ProjectName, Sender, TaskCommand, TaskSize,
};
use kas_store::open_in_memory;
use time::OffsetDateTime;
use uuid::Uuid;

mod common;

#[tokio::test]
async fn task_plan_fields_round_trip_through_store() {
    let store = open_in_memory().expect("store");
    let project = ProjectId::from_uuid(Uuid::from_u128(41));
    let mut entity = Project::new(
        project,
        ProjectName::new("Plan fields").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity.set_root(abs_path("plan-task-fields")).expect("root");
    store.projects().save(&entity).await.expect("project");

    let node = PlanNodeId::from_uuid(Uuid::from_u128(42));
    let started = OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("started");
    let finished = OffsetDateTime::from_unix_timestamp(1_700_000_100).expect("finished");
    let mut task = common::sample_task(43, project, "Linked");
    task.set_nodes(vec![node]).expect("nodes");
    task.set_estimate(Some(Estimate::Size(TaskSize::M)));
    task.add_decision("use passkeys", Sender::User, started)
        .expect("decision");
    task.apply_at(TaskCommand::Start, started).expect("start");
    task.apply_at(TaskCommand::SubmitForReview, started)
        .expect("review");
    task.apply_at(TaskCommand::Approve, finished).expect("done");
    store.tasks().save(&task).await.expect("save");

    let loaded = store
        .tasks()
        .get(task.id())
        .await
        .expect("get")
        .expect("row");
    assert_eq!(loaded.nodes(), &[node]);
    assert_eq!(loaded.estimate(), Some(Estimate::Size(TaskSize::M)));
    assert_eq!(loaded.started_at(), Some(started));
    assert_eq!(loaded.finished_at(), Some(finished));
    assert_eq!(loaded.decisions(), task.decisions());
}

#[tokio::test]
async fn old_task_payload_without_plan_fields_loads() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("fixture.db");
    common::load_fixture_sql(&path, 15);
    let store = kas_store::open(&path).expect("migrate v15");
    let projects = store.projects().list().await.expect("projects");
    let tasks = store
        .tasks()
        .list_by_project(projects[0].id())
        .await
        .expect("tasks");
    assert_ne!(tasks.len(), 0);
    for task in tasks {
        assert_eq!(task.nodes(), []);
        assert_eq!(task.estimate(), None);
        assert_eq!(task.started_at(), None);
        assert_eq!(task.finished_at(), None);
        assert_eq!(task.decisions(), []);
    }
}
