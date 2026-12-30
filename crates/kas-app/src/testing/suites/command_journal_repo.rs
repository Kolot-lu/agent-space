//! Behaviour suite for [`CommandJournalRepo`].

use crate::ports::{CommandJournalRepo, ProjectRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{
    AgentId, CommandClass, CommandId, CommandOrigin, CommandRun, CommandStep, ProjectId, TaskId,
    WaitMode,
};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Runs the generic command-journal checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn CommandJournalRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(770));
    save_suite_project(projects, project, "Journal", "command-journal").await;
    let (Some(older), Some(mut newer)) = (queued(project, 2, 1), queued(project, 1, 2)) else {
        return;
    };
    assert!(repo.save(&newer).await.is_ok());
    assert!(repo.save(&older).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.list().await),
        Some(vec![older.clone(), newer.clone()])
    );

    let started = newer.apply(CommandStep::Start { pid: Some(4) }, newer.queued_at());
    assert!(started.is_ok());
    assert!(repo.save(&newer).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.list().await),
        Some(vec![older.clone(), newer.clone()])
    );

    assert!(repo.remove(older.id()).await.is_ok());
    assert!(repo.remove(older.id()).await.is_ok());
    assert_eq!(unwrap_ok(repo.list().await), Some(vec![newer]));
}

fn queued(project: ProjectId, id: u128, minute: i64) -> Option<CommandRun> {
    let mut run = CommandRun::new(
        CommandId::from_uuid(Uuid::from_u128(id)),
        project,
        Some(AgentId::from_uuid(Uuid::from_u128(5))),
        CommandOrigin::RunCommand,
        vec!["cargo".into(), "test".into()],
        std::env::temp_dir(),
        CommandClass::Test,
        WaitMode::Notify,
        OffsetDateTime::UNIX_EPOCH + Duration::minutes(minute),
    )
    .ok()?;
    // Who started it and why must survive a restart with the rest of the run.
    run.set_context(
        Some(TaskId::from_uuid(Uuid::from_u128(7))),
        Some("core-2".into()),
        Some("Full check"),
    );
    Some(run)
}
