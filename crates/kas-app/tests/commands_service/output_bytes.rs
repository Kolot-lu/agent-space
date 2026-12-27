//! Command-output byte counters on finished runs.

use super::support::{
    await_deliveries, await_status, extra_project, fixture, other_req, quick_script,
    seed_idle_agent,
};
use kas_app::ports::{OutputBytesFilter, OutputBytesRepo};
use kas_app::testing::{FakeCommandRunner, FakeProgressParsers, manual_governor};
use kas_app::{
    AppError, AppResult, CommandDeps, CommandLimits, CommandService, MessageDeliverer,
    ProgressParsers, ProjectScope, RunCommandRequest, SystemMonitor,
};
use kas_domain::{CommandStatus, ProjectId, WaitMode};
use std::sync::Arc;
use time::OffsetDateTime;

struct FailingBytes;

#[async_trait::async_trait]
impl OutputBytesRepo for FailingBytes {
    async fn set_raw(&self, _run: &kas_app::ports::OutputRunRef, _raw_bytes: u64) -> AppResult<()> {
        Err(AppError::Storage("bytes unavailable".into()))
    }

    async fn add_delivered(
        &self,
        _run: &kas_app::ports::OutputRunRef,
        _bytes: u64,
    ) -> AppResult<()> {
        Err(AppError::Storage("bytes unavailable".into()))
    }

    async fn totals(&self, _filter: OutputBytesFilter) -> AppResult<kas_app::ports::OutputBytes> {
        Err(AppError::Storage("bytes unavailable".into()))
    }
}

fn all_filter(project: ProjectId) -> OutputBytesFilter {
    OutputBytesFilter {
        project: Some(project),
        agent: None,
        since: OffsetDateTime::UNIX_EPOCH,
    }
}

fn raw_of(lines: &[&str]) -> u64 {
    lines.iter().map(|line| line.len() as u64 + 1).sum()
}

fn notify_req(fx: &super::support::Fixture, agent: kas_domain::AgentId) -> RunCommandRequest {
    let mut req = other_req(fx, vec!["printf".into(), "bytes".into()]);
    req.wait = WaitMode::Notify;
    req.agent = Some(agent);
    req
}

#[tokio::test]
async fn notify_run_records_raw_and_result_prompt_bytes() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "bytes").await;
    let lines = ["alpha", "bravo-line"];
    fx.runner.push_script(quick_script(lines.to_vec(), 0));
    let run = fx.service.run(notify_req(&fx, agent.id())).await.unwrap();
    await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    await_deliveries(&fx, 1).await;
    let prompt_len = fx.deliverer.recorded()[0].1.len() as u64;
    let totals = fx
        .output_bytes
        .totals(all_filter(fx.project_id))
        .await
        .unwrap();
    assert_eq!(totals.raw_bytes, raw_of(&lines));
    assert_eq!(totals.delivered_bytes, prompt_len);
}

#[tokio::test]
async fn ui_run_without_agent_leaves_no_row() {
    let fx = fixture().await;
    fx.runner.push_script(quick_script(vec!["ui-line"], 0));
    let run = fx
        .service
        .run(other_req(&fx, vec!["printf".into(), "ui".into()]))
        .await
        .unwrap();
    await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    let ui = fx
        .output_bytes
        .totals(all_filter(fx.project_id))
        .await
        .unwrap();
    assert_eq!(ui.raw_bytes, 0);
    assert_eq!(ui.delivered_bytes, 0);
    fx.service
        .note_delivered(ProjectScope::Owner, run.id(), 12)
        .await;
    let after_note = fx
        .output_bytes
        .totals(all_filter(fx.project_id))
        .await
        .unwrap();
    assert_eq!(after_note.delivered_bytes, 0);
    let agent = seed_idle_agent(&fx, "kept").await;
    fx.runner.push_script(quick_script(vec!["agent-line"], 0));
    let agent_run = fx.service.run(notify_req(&fx, agent.id())).await.unwrap();
    await_status(&fx.service, agent_run.id(), CommandStatus::is_finished).await;
    await_deliveries(&fx, 1).await;
    let agent_totals = fx
        .output_bytes
        .totals(all_filter(fx.project_id))
        .await
        .unwrap();
    assert!(agent_totals.raw_bytes > 0);
}

#[tokio::test]
async fn note_delivered_adds_and_foreign_scope_is_noop() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "note").await;
    fx.runner.push_script(quick_script(vec!["one"], 0));
    let mut req = other_req(&fx, vec!["printf".into(), "one".into()]);
    req.agent = Some(agent.id());
    let run = fx.service.run(req).await.unwrap();
    await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    let before = fx
        .output_bytes
        .totals(all_filter(fx.project_id))
        .await
        .unwrap();
    fx.service
        .note_delivered(ProjectScope::Project(fx.project_id), run.id(), 12)
        .await;
    let after = fx
        .output_bytes
        .totals(all_filter(fx.project_id))
        .await
        .unwrap();
    assert_eq!(after.delivered_bytes, before.delivered_bytes + 12);
    let (other, _root) = extra_project(&fx, "other").await;
    fx.service
        .note_delivered(ProjectScope::Project(other), run.id(), 99)
        .await;
    let foreign = fx
        .output_bytes
        .totals(all_filter(fx.project_id))
        .await
        .unwrap();
    assert_eq!(foreign.delivered_bytes, after.delivered_bytes);
}

#[tokio::test]
async fn repo_failure_does_not_fail_the_run() {
    let fx = fixture().await;
    let settings = Arc::clone(&fx.settings) as Arc<dyn kas_app::SettingsRepo>;
    let runner = Arc::new(FakeCommandRunner::new());
    runner.push_script(quick_script(vec!["ok"], 0));
    let deps = CommandDeps {
        output_bytes: Some(Arc::new(FailingBytes) as Arc<dyn OutputBytesRepo>),
        journal: None,
        history: None,
        runner: Arc::clone(&runner) as Arc<dyn kas_app::ports::CommandRunner>,
        parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>,
        monitor: Arc::clone(&fx.monitor) as Arc<dyn SystemMonitor>,
        deliverer: Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
        clock: Arc::clone(&fx.clock) as Arc<dyn kas_app::Clock>,
        agents: Arc::clone(&fx.deps.agents),
        projects: Arc::clone(&fx.deps.projects),
        bus: Arc::clone(&fx.bus) as Arc<dyn kas_app::EventBus>,
        ids: Arc::clone(&fx.deps.ids),
        settings: Arc::clone(&settings),
        run_logs: None,
        storage: None,
    };
    let service = CommandService::new(deps, manual_governor(settings, CommandLimits::default()));
    let agent = seed_idle_agent(&fx, "fail").await;
    let mut req = other_req(&fx, vec!["printf".into(), "ok".into()]);
    req.agent = Some(agent.id());
    let run = service.run(req).await.unwrap();
    let finished = await_status(&service, run.id(), CommandStatus::is_finished).await;
    assert!(matches!(finished.status(), CommandStatus::Exited { .. }));
}
