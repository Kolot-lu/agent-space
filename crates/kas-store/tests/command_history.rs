//! Run costs of commands in SQLite.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{COMMAND_HISTORY_KEEP, CommandHistoryRepo, ProjectRepo, RunSample};
use kas_domain::test_support::abs_path;
use kas_domain::{Project, ProjectId, ProjectName};
use kas_store::{Store, open_in_memory};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

async fn project(store: &Store, n: u128) -> ProjectId {
    let id = ProjectId::from_uuid(Uuid::from_u128(n));
    let mut project = Project::new(
        id,
        ProjectName::new(format!("p{n}")).unwrap(),
        OffsetDateTime::UNIX_EPOCH,
    );
    project.set_root(abs_path(format!("p{n}"))).unwrap();
    store.projects().save(&project).await.unwrap();
    id
}

fn sample(day: i64, seconds: i64) -> RunSample {
    RunSample {
        at: OffsetDateTime::UNIX_EPOCH + Duration::days(day),
        duration: Duration::seconds(seconds),
        peak_rss_bytes: (seconds % 2 == 0).then_some(1 << 30),
        succeeded: seconds % 3 != 0,
    }
}

#[tokio::test]
async fn keeps_the_newest_runs_of_each_command() {
    let store = open_in_memory().unwrap();
    let id = project(&store, 1).await;
    let history = store.command_history();
    for seconds in 1..=7 {
        history.record(id, "a", sample(0, seconds)).await.unwrap();
    }
    history.record(id, "b", sample(0, 2)).await.unwrap();

    let kept = history.recent(id, "a").await.unwrap();

    assert_eq!(kept.len(), COMMAND_HISTORY_KEEP);
    assert_eq!(kept[0], sample(0, 7));
    assert_eq!(kept[4], sample(0, 3));
    assert_eq!(history.recent(id, "b").await.unwrap(), [sample(0, 2)]);
}

#[tokio::test]
async fn old_runs_and_runs_of_removed_projects_go() {
    let store = open_in_memory().unwrap();
    let (one, two) = (project(&store, 1).await, project(&store, 2).await);
    let history = store.command_history();
    history.record(one, "a", sample(0, 1)).await.unwrap();
    history.record(two, "a", sample(31, 1)).await.unwrap();
    assert_eq!(history.recent(one, "a").await.unwrap(), []);

    store.projects().delete(two).await.unwrap();

    assert_eq!(history.recent(two, "a").await.unwrap(), []);
}
