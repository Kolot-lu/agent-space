//! Behaviour suite for [`OutputBytesRepo`].

use crate::ports::{OutputBytesFilter, OutputBytesRepo, OutputRunRef, ProjectRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{AgentId, CommandId, ProjectId};
use time::{Date, Month, OffsetDateTime, Time};
use uuid::Uuid;

/// Runs the generic output-bytes checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn OutputBytesRepo) {
    let add = project(1);
    let order = project(2);
    let filter_a = project(3);
    let filter_b = project(4);
    let saturate = project(5);
    save_suite_project(projects, add, "OutAdd", "output-bytes-add").await;
    save_suite_project(projects, order, "OutOrder", "output-bytes-order").await;
    save_suite_project(projects, filter_a, "OutFiltA", "output-bytes-fa").await;
    save_suite_project(projects, filter_b, "OutFiltB", "output-bytes-fb").await;
    save_suite_project(projects, saturate, "OutSat", "output-bytes-sat").await;
    set_then_add_twice(repo, add).await;
    upsert_either_order(repo, order).await;
    filters(repo, filter_a, filter_b).await;
    kept_out_saturates(repo, saturate).await;
}

fn project(n: u128) -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(90 + n))
}

fn at(hour: u8) -> Option<OffsetDateTime> {
    Date::from_calendar_date(2026, Month::April, 4)
        .ok()?
        .with_time(Time::from_hms(hour, 0, 0).ok()?)
        .assume_utc()
        .into()
}

fn run_ref(run: u128, project: ProjectId, agent: Option<u128>, hour: u8) -> Option<OutputRunRef> {
    Some(OutputRunRef {
        run: CommandId::from_uuid(Uuid::from_u128(run)),
        project,
        agent: agent.map(|id| AgentId::from_uuid(Uuid::from_u128(id))),
        at: at(hour)?,
    })
}

fn window(project: ProjectId, agent: Option<AgentId>, hour: u8) -> OutputBytesFilter {
    OutputBytesFilter {
        project: Some(project),
        agent,
        since: at(hour).unwrap_or(OffsetDateTime::UNIX_EPOCH),
    }
}

async fn set_then_add_twice(repo: &dyn OutputBytesRepo, project: ProjectId) {
    let Some(run) = run_ref(1, project, Some(11), 10) else {
        return;
    };
    assert!(repo.set_raw(&run, 100).await.is_ok());
    assert!(repo.add_delivered(&run, 10).await.is_ok());
    assert!(repo.add_delivered(&run, 5).await.is_ok());
    let Some(totals) = unwrap_ok(repo.totals(window(project, None, 0)).await) else {
        return;
    };
    assert_eq!(totals.raw_bytes, 100);
    assert_eq!(totals.delivered_bytes, 15);
}

async fn upsert_either_order(repo: &dyn OutputBytesRepo, project: ProjectId) {
    let Some(first) = run_ref(2, project, Some(12), 11) else {
        return;
    };
    assert!(repo.add_delivered(&first, 7).await.is_ok());
    assert!(repo.set_raw(&first, 40).await.is_ok());
    let Some(second) = run_ref(3, project, Some(12), 11) else {
        return;
    };
    assert!(repo.set_raw(&second, 50).await.is_ok());
    assert!(repo.add_delivered(&second, 9).await.is_ok());
    let Some(totals) = unwrap_ok(repo.totals(window(project, None, 11)).await) else {
        return;
    };
    assert_eq!(totals.raw_bytes, 90);
    assert_eq!(totals.delivered_bytes, 16);
}

async fn filters(repo: &dyn OutputBytesRepo, project: ProjectId, other: ProjectId) {
    let Some(a) = run_ref(4, project, Some(21), 8) else {
        return;
    };
    let Some(b) = run_ref(5, project, Some(22), 12) else {
        return;
    };
    let Some(c) = run_ref(6, other, Some(21), 12) else {
        return;
    };
    assert!(repo.set_raw(&a, 10).await.is_ok());
    assert!(repo.set_raw(&b, 20).await.is_ok());
    assert!(repo.set_raw(&c, 30).await.is_ok());
    let Some(by_project) = unwrap_ok(repo.totals(window(project, None, 0)).await) else {
        return;
    };
    assert_eq!(by_project.raw_bytes, 30);
    let agent = AgentId::from_uuid(Uuid::from_u128(21));
    let Some(by_agent) = unwrap_ok(repo.totals(window(project, Some(agent), 0)).await) else {
        return;
    };
    assert_eq!(by_agent.raw_bytes, 10);
    let Some(since) = unwrap_ok(repo.totals(window(project, None, 12)).await) else {
        return;
    };
    assert_eq!(since.raw_bytes, 20);
}

async fn kept_out_saturates(repo: &dyn OutputBytesRepo, project: ProjectId) {
    let Some(run) = run_ref(7, project, None, 14) else {
        return;
    };
    assert!(repo.set_raw(&run, 4).await.is_ok());
    assert!(repo.add_delivered(&run, 10).await.is_ok());
    let Some(totals) = unwrap_ok(repo.totals(window(project, None, 14)).await) else {
        return;
    };
    assert_eq!(totals.kept_out(), 0);
}

#[cfg(test)]
mod fake_suite {
    use super::run;
    use crate::testing::repos::{FakeOutputBytesRepo, InMemoryProjectRepo};

    #[tokio::test]
    async fn fake_output_bytes_repo_suite() {
        let projects = InMemoryProjectRepo::new();
        let repo = FakeOutputBytesRepo::new();
        run(&projects, &repo).await;
    }
}
