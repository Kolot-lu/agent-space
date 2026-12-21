//! Model-stats service: window, scope, unattributed tasks and fake-scale timing.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::too_many_lines)]

mod fx;

use fx::{add_project, finish_on, finish_task, fixture, save_agent};
use kas_app::{AppError, ProjectScope};
use kas_domain::StatsWindow;
use std::time::Instant;

#[tokio::test]
async fn window_keeps_tasks_finished_inside_the_range() {
    let fx = fixture().await;
    let agent = save_agent(&fx, fx.project, "hand").await;
    finish_task(&fx, fx.project, "old", agent, 10, true).await;
    fx.clock.advance(std::time::Duration::from_hours(240));
    finish_task(&fx, fx.project, "new", agent, 20, true).await;
    let recent = fx
        .stats
        .model_stats(
            ProjectScope::Owner,
            Some(fx.project),
            StatsWindow::Last7Days,
        )
        .await
        .expect("recent");
    assert_eq!(recent.rows[0].tasks, 1);
    let all = fx
        .stats
        .model_stats(ProjectScope::Owner, Some(fx.project), StatsWindow::All)
        .await
        .expect("all");
    assert_eq!(all.rows[0].tasks, 2);
}

#[tokio::test]
async fn token_scope_hides_a_foreign_project() {
    let fx = fixture().await;
    let other = tempfile::tempdir().expect("temp");
    let foreign = add_project(&fx, "Other", &other).await;
    let err = fx
        .stats
        .model_stats(
            ProjectScope::Project(fx.project),
            Some(foreign),
            StatsWindow::All,
        )
        .await
        .expect_err("foreign");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}

#[tokio::test]
async fn owner_without_project_covers_every_project() {
    let fx = fixture().await;
    let other = tempfile::tempdir().expect("temp");
    let second = add_project(&fx, "Second", &other).await;
    let first_agent = save_agent(&fx, fx.project, "one").await;
    let second_agent = save_agent(&fx, second, "two").await;
    finish_task(&fx, fx.project, "a", first_agent, 10, true).await;
    finish_task(&fx, second, "b", second_agent, 30, true).await;
    let stats = fx
        .stats
        .model_stats(ProjectScope::Owner, None, StatsWindow::All)
        .await
        .expect("all projects");
    assert_eq!(stats.rows[0].tasks, 2);
}

#[tokio::test]
async fn done_task_without_ledger_is_unattributed() {
    let fx = fixture().await;
    let agent = save_agent(&fx, fx.project, "hand").await;
    finish_task(&fx, fx.project, "bare", agent, 0, false).await;
    let stats = fx
        .stats
        .model_stats(ProjectScope::Owner, Some(fx.project), StatsWindow::All)
        .await
        .expect("stats");
    assert_eq!(stats.rows.len(), 0);
    assert_eq!(stats.unattributed, 1);
}

#[tokio::test]
async fn two_hundred_tasks_finish_under_one_second_on_fakes() {
    let fx = fixture().await;
    let agent = save_agent(&fx, fx.project, "hand").await;
    for i in 0..200 {
        finish_task(&fx, fx.project, &format!("t{i}"), agent, 5, false).await;
    }
    let start = Instant::now();
    let stats = fx
        .stats
        .model_stats(ProjectScope::Owner, Some(fx.project), StatsWindow::All)
        .await
        .expect("stats");
    assert!(start.elapsed() < std::time::Duration::from_secs(1));
    assert_eq!(stats.rows[0].tasks, 200);
}

#[tokio::test]
async fn hint_appears_when_a_cheaper_model_qualifies() {
    let fx = fixture().await;
    let agent = save_agent(&fx, fx.project, "hand").await;
    for i in 0..5 {
        finish_on(
            &fx,
            fx.project,
            &format!("opus{i}"),
            agent,
            100,
            false,
            "opus",
        )
        .await;
        finish_on(
            &fx,
            fx.project,
            &format!("sonnet{i}"),
            agent,
            50,
            false,
            "sonnet",
        )
        .await;
    }
    let stats = fx
        .stats
        .model_stats(ProjectScope::Owner, Some(fx.project), StatsWindow::All)
        .await
        .expect("stats");
    assert_eq!(stats.hints.len(), 1);
    assert_eq!(stats.hints[0].suggested.1, "sonnet");
    assert_eq!(stats.hints[0].current.1, "opus");
}

#[tokio::test]
async fn all_projects_returns_rows_without_hints() {
    let fx = fixture().await;
    let other = tempfile::tempdir().expect("temp");
    let second = add_project(&fx, "Second", &other).await;
    let first_agent = save_agent(&fx, fx.project, "one").await;
    let second_agent = save_agent(&fx, second, "two").await;
    seed_hint_pair(&fx, fx.project, first_agent, "a").await;
    seed_hint_pair(&fx, second, second_agent, "b").await;
    let all = fx
        .stats
        .model_stats(ProjectScope::Owner, None, StatsWindow::All)
        .await
        .expect("all projects");
    assert_ne!(all.rows.len(), 0);
    assert_eq!(all.hints.len(), 0);
    let one = fx
        .stats
        .model_stats(ProjectScope::Owner, Some(fx.project), StatsWindow::All)
        .await
        .expect("one project");
    assert_eq!(one.hints.len(), 1);
}

async fn seed_hint_pair(
    fx: &fx::Fx,
    project: kas_domain::ProjectId,
    agent: kas_domain::AgentId,
    prefix: &str,
) {
    for i in 0..5 {
        finish_on(
            fx,
            project,
            &format!("{prefix}-opus{i}"),
            agent,
            100,
            false,
            "opus",
        )
        .await;
        finish_on(
            fx,
            project,
            &format!("{prefix}-sonnet{i}"),
            agent,
            50,
            false,
            "sonnet",
        )
        .await;
    }
}
