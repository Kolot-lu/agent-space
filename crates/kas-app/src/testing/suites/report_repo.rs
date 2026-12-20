//! Behaviour suite for [`ReportRepo`].

use crate::ports::{ProjectRepo, ReportRepo, TaskRepo};
use crate::testing::suites::helpers::{save_suite_project, todo_task, unwrap_ok};
use kas_domain::{AgentId, NewReport, ProjectId, Report, ReportId, ReportOutcome, TaskId};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Runs the generic report-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, tasks: &dyn TaskRepo, repo: &dyn ReportRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(21));
    let other = ProjectId::from_uuid(Uuid::from_u128(22));
    save_suite_project(projects, project, "RepAlpha", "report-suite-a").await;
    save_suite_project(projects, other, "RepBeta", "report-suite-b").await;
    let task_a = TaskId::from_uuid(Uuid::from_u128(31));
    let task_b = TaskId::from_uuid(Uuid::from_u128(32));
    persist_task(tasks, task_a, project, "one").await;
    persist_task(tasks, task_b, project, "two").await;

    let missing = ReportId::from_uuid(Uuid::from_u128(90));
    assert_eq!(unwrap_ok(repo.get(missing).await).flatten(), None);
    assert_eq!(
        unwrap_ok(repo.list_by_project(project, 10).await)
            .unwrap_or_default()
            .len(),
        0
    );
    assert_eq!(
        unwrap_ok(repo.list_by_task(task_a).await)
            .unwrap_or_default()
            .len(),
        0
    );

    let t0 = OffsetDateTime::UNIX_EPOCH;
    let (Some(first), Some(second), Some(third), Some(foreign)) = (
        must_report(1, project, Some(task_a), t0, "first"),
        must_report(
            2,
            project,
            Some(task_a),
            t0 + Duration::seconds(1),
            "second",
        ),
        must_report(3, project, Some(task_b), t0 + Duration::seconds(2), "third"),
        must_report(4, other, None, t0 + Duration::seconds(3), "other"),
    ) else {
        return;
    };
    for row in [&first, &second, &third, &foreign] {
        assert!(repo.save(row).await.is_ok());
    }

    let loaded = unwrap_ok(repo.get(first.id()).await).flatten();
    assert_eq!(loaded.as_ref().map(Report::summary), Some("first"));
    let listed = unwrap_ok(repo.list_by_project(project, 2).await).unwrap_or_default();
    assert_eq!(ids(&listed), vec![third.id(), second.id()]);
    let by_task = unwrap_ok(repo.list_by_task(task_a).await).unwrap_or_default();
    assert_eq!(ids(&by_task), vec![first.id(), second.id()]);

    let agent = first.agent();
    let Some(later) = must_report_for_agent(
        5,
        project,
        agent,
        Some(task_b),
        t0 + Duration::seconds(4),
        "later",
    ) else {
        return;
    };
    assert!(repo.save(&later).await.is_ok());
    let latest = unwrap_ok(repo.latest_by_agent(agent).await).flatten();
    assert_eq!(latest.as_ref().map(Report::id), Some(later.id()));
    let missing_agent = AgentId::from_uuid(Uuid::from_u128(99));
    assert_eq!(
        unwrap_ok(repo.latest_by_agent(missing_agent).await).flatten(),
        None
    );
}

async fn persist_task(tasks: &dyn TaskRepo, id: TaskId, project: ProjectId, title: &str) {
    if let Some(task) = todo_task(id, project, title) {
        assert!(tasks.save(&task).await.is_ok());
    }
}

fn ids(rows: &[Report]) -> Vec<ReportId> {
    rows.iter().map(Report::id).collect()
}

fn must_report(
    n: u128,
    project: ProjectId,
    task: Option<TaskId>,
    at: OffsetDateTime,
    summary: &str,
) -> Option<Report> {
    must_report_for_agent(
        n,
        project,
        AgentId::from_uuid(Uuid::from_u128(40 + n)),
        task,
        at,
        summary,
    )
}

fn must_report_for_agent(
    n: u128,
    project: ProjectId,
    agent: AgentId,
    task: Option<TaskId>,
    at: OffsetDateTime,
    summary: &str,
) -> Option<Report> {
    unwrap_ok(Report::new(
        NewReport {
            project,
            agent,
            task,
            outcome: if task.is_some() {
                ReportOutcome::Completed
            } else {
                ReportOutcome::Failed
            },
            summary: summary.into(),
            files_changed: Vec::new(),
            learnings: Vec::new(),
            blockers: None,
        },
        ReportId::from_uuid(Uuid::from_u128(50 + n)),
        at,
    ))
}
