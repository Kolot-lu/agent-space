//! Behaviour suite for [`ContextSnapshotRepo`].

use crate::ports::{ContextSnapshot, ContextSnapshotRepo, ProjectRepo, TaskRepo};
use crate::testing::suites::helpers::{save_suite_project, todo_task};
use kas_domain::{
    AgentId, ContextPack, MemoryRecordId, MessageId, PackItem, PackSection, PackSectionKind,
    PackSource, ProjectId, TaskId,
};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Runs the generic [`ContextSnapshotRepo`] checks against `repo`.
///
/// Creates a parent project and two tasks first so SQLite foreign keys succeed.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(projects: &dyn ProjectRepo, tasks: &dyn TaskRepo, repo: &dyn ContextSnapshotRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(61));
    save_suite_project(projects, project, "SnapAlpha", "snapshot-suite").await;
    let first_task = TaskId::from_uuid(Uuid::from_u128(71));
    let second_task = TaskId::from_uuid(Uuid::from_u128(72));
    save_task(tasks, first_task, project, "first").await;
    save_task(tasks, second_task, project, "second").await;

    let missing = TaskId::from_uuid(Uuid::from_u128(90));
    assert!(matches!(repo.latest(missing).await, Ok(None)));

    let older_at = OffsetDateTime::UNIX_EPOCH;
    let newer_at = older_at + Duration::seconds(1);
    let older = snapshot(
        first_task,
        81,
        pack(first_task, older_at, "older"),
        older_at,
    );
    let newer = snapshot(
        first_task,
        82,
        pack(first_task, newer_at, "newer"),
        newer_at,
    );
    let other = snapshot(
        second_task,
        83,
        pack(second_task, newer_at, "other"),
        newer_at,
    );

    assert!(repo.save(&older).await.is_ok());
    assert!(repo.save(&newer).await.is_ok());
    assert!(repo.save(&other).await.is_ok());

    let latest = repo.latest(first_task).await.ok().flatten();
    assert_eq!(
        latest.as_ref().map(|row| row.agent),
        Some(AgentId::from_uuid(Uuid::from_u128(82)))
    );
    assert_eq!(
        latest
            .as_ref()
            .and_then(|row| row.pack.notes.first())
            .map(String::as_str),
        Some("newer")
    );
    assert_eq!(
        latest.as_ref().map(|row| sources(&row.pack)),
        Some(all_sources(first_task))
    );

    let other_latest = repo.latest(second_task).await.ok().flatten();
    assert_eq!(
        other_latest
            .as_ref()
            .and_then(|row| row.pack.notes.first())
            .map(String::as_str),
        Some("other")
    );
}

async fn save_task(tasks: &dyn TaskRepo, id: TaskId, project: ProjectId, title: &str) {
    let Some(task) = todo_task(id, project, title) else {
        return;
    };
    assert!(tasks.save(&task).await.is_ok());
}

fn snapshot(task: TaskId, agent: u128, pack: ContextPack, at: OffsetDateTime) -> ContextSnapshot {
    ContextSnapshot {
        task,
        agent: AgentId::from_uuid(Uuid::from_u128(agent)),
        pack,
        delivered_at: at,
    }
}

fn pack(task: TaskId, at: OffsetDateTime, note: &str) -> ContextPack {
    let items: Vec<PackItem> = all_sources(task)
        .into_iter()
        .enumerate()
        .map(|(index, source)| PackItem {
            text: format!("item {index}"),
            tokens: 1,
            source,
        })
        .collect();
    let tokens = u32::try_from(items.len()).unwrap_or(u32::MAX);
    ContextPack {
        task,
        budget: 4000,
        tokens,
        sections: vec![PackSection {
            kind: PackSectionKind::Task,
            items,
            tokens,
            dropped: 0,
        }],
        notes: vec![note.to_owned()],
        built_at: at,
    }
}

fn all_sources(task: TaskId) -> Vec<PackSource> {
    vec![
        PackSource::Task(task),
        PackSource::Record(MemoryRecordId::from_uuid(Uuid::from_u128(91))),
        PackSource::Summary {
            path: "crates/app".into(),
        },
        PackSource::Symbol {
            path: "src/lib.rs".into(),
            qualified: "run".into(),
        },
        PackSource::Message(MessageId::from_uuid(Uuid::from_u128(92))),
    ]
}

fn sources(pack: &ContextPack) -> Vec<PackSource> {
    pack.sections
        .iter()
        .flat_map(|section| section.items.iter().map(|item| item.source.clone()))
        .collect()
}
