//! Usage ledger, budgets, delivery hook, spawn guard and backfill on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::too_many_lines)]

mod fx;

use fx::{budget_events, fixture, run_turn, spawn_role, tokens, try_spawn_role};
use kas_app::ports::OutputBytesRepo;
use kas_app::{BudgetInput, Clock, ProjectScope, TaskService, UsageRepo};
use kas_domain::{AgentEventKind, AgentStatus, BudgetPeriod, BudgetScope, RoleName};
use time::{OffsetDateTime, UtcOffset};

#[tokio::test]
async fn delivered_usage_appends_one_row_with_task_role_model() {
    let fx = fixture().await;
    let agent = spawn_role(&fx, "hand", "core").await;
    let tasks = TaskService::new(fx.deps.clone());
    let task = kas_app::testing::create_titled_task(&tasks, fx.project, "ledger").await;
    kas_app::testing::assign_and_start(&tasks, task, agent.id()).await;
    run_turn(&fx, &agent, 42).await;
    let rows = fx
        .repo
        .totals(
            kas_app::UsageFilter {
                project: Some(fx.project),
                since: OffsetDateTime::UNIX_EPOCH,
                task: None,
                role: None,
                offset: UtcOffset::UTC,
            },
            kas_domain::UsageGroup::Task,
        )
        .await
        .expect("totals");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1.total(), 42);
    let by_role = fx
        .usage
        .summary(
            ProjectScope::Owner,
            Some(fx.project),
            kas_domain::UsageWindow::All,
            kas_domain::UsageGroup::Role,
        )
        .await
        .expect("summary");
    assert_eq!(by_role.rows[0].key(), "core");
    let by_model = fx
        .usage
        .summary(
            ProjectScope::Owner,
            Some(fx.project),
            kas_domain::UsageWindow::All,
            kas_domain::UsageGroup::Model,
        )
        .await
        .expect("model");
    assert_eq!(by_model.rows[0].key(), "opus");
}

#[tokio::test]
async fn warning_once_per_period_and_again_next_period() {
    let fx = fixture().await;
    let agent = spawn_role(&fx, "hand", "core").await;
    save_project_cap(&fx, BudgetPeriod::Day, 100).await;
    run_turn(&fx, &agent, 80).await;
    assert_eq!(budget_events(&fx), 1);
    run_turn(&fx, &agent, 5).await;
    assert_eq!(budget_events(&fx), 1);
    fx.clock.advance(std::time::Duration::from_hours(24));
    run_turn(&fx, &agent, 80).await;
    assert_eq!(budget_events(&fx), 2);
}

#[tokio::test]
async fn exceeded_pauses_only_agents_in_scope() {
    let fx = fixture().await;
    let core = spawn_role(&fx, "corehand", "core").await;
    let ui = spawn_role(&fx, "uihand", "ui").await;
    save_cap(
        &fx,
        BudgetScope::Role(fx.project, RoleName::new("core").expect("role")),
        BudgetPeriod::Total,
        50,
    )
    .await;
    fx.agents
        .send_input(ProjectScope::Owner, core.id(), "go".into())
        .await
        .expect("core");
    fx.agents
        .send_input(ProjectScope::Owner, ui.id(), "go".into())
        .await
        .expect("ui");
    fx.connector
        .session(core.id())
        .expect("session")
        .emit(AgentEventKind::Usage { usage: tokens(50) })
        .await;
    let core_now = fx
        .agents
        .get(ProjectScope::Owner, core.id())
        .await
        .expect("core");
    let ui_now = fx
        .agents
        .get(ProjectScope::Owner, ui.id())
        .await
        .expect("ui");
    assert!(matches!(
        core_now.status(),
        AgentStatus::Paused | AgentStatus::Pausing
    ));
    assert_eq!(*ui_now.status(), AgentStatus::Running);
}

#[tokio::test]
async fn spawn_in_exceeded_scope_is_refused() {
    let fx = fixture().await;
    let agent = spawn_role(&fx, "hand", "core").await;
    save_project_cap(&fx, BudgetPeriod::Total, 10).await;
    run_turn(&fx, &agent, 10).await;
    let err = try_spawn_role(&fx, "other", "core")
        .await
        .expect_err("refused");
    assert!(matches!(err, kas_app::AppError::Validation(text) if text.contains("token budget")));
}

#[tokio::test]
async fn backfill_matches_event_log_and_runs_once() {
    let fx = fixture().await;
    let agent = spawn_role(&fx, "hand", "core").await;
    append_usage(&fx, agent.id(), 7).await;
    append_usage(&fx, agent.id(), 5).await;
    let written = fx.usage.backfill(fx.project).await.expect("backfill");
    assert_eq!(written, 2);
    let sum = fx
        .repo
        .sum(kas_app::UsageFilter {
            project: Some(fx.project),
            since: OffsetDateTime::UNIX_EPOCH,
            task: None,
            role: None,
            offset: UtcOffset::UTC,
        })
        .await
        .expect("sum");
    let scanned = kas_app::event_tokens(&fx.deps, fx.project, OffsetDateTime::UNIX_EPOCH)
        .await
        .expect("scan");
    assert_eq!(sum, scanned);
    assert_eq!(fx.usage.backfill(fx.project).await.expect("again"), 0);
}

#[tokio::test]
async fn autonomy_event_tokens_share_the_usage_scan() {
    let fx = fixture().await;
    let agent = spawn_role(&fx, "hand", "core").await;
    append_usage(&fx, agent.id(), 9).await;
    let scanned = kas_app::event_tokens(&fx.deps, fx.project, OffsetDateTime::UNIX_EPOCH)
        .await
        .expect("scan");
    assert_eq!(scanned, 9);
    let budget_src = include_str!("../../src/services/autonomy/budget.rs");
    assert!(!budget_src.contains("AgentEventKind::Usage"));
}

#[tokio::test]
async fn hint_lines_empty_when_all_ok_and_one_per_warning_or_exceeded() {
    let fx = fixture().await;
    let agent = spawn_role(&fx, "hand", "core").await;
    save_project_cap(&fx, BudgetPeriod::Total, 100).await;
    assert_eq!(
        fx.usage.hint_lines(fx.project).await.expect("hints"),
        Vec::<String>::new()
    );
    run_turn(&fx, &agent, 80).await;
    let warning = fx.usage.hint_lines(fx.project).await.expect("warning");
    assert_eq!(warning.len(), 1);
    assert!(warning[0].contains("token budget"));
    assert!(warning[0].contains("prefer smaller models or fewer parallel workers"));
    run_turn(&fx, &agent, 30).await;
    let exceeded = fx.usage.hint_lines(fx.project).await.expect("exceeded");
    assert_eq!(exceeded.len(), 1);
    assert!(exceeded[0].contains("at 110 %"));
}

async fn save_project_cap(fx: &fx::Fx, period: BudgetPeriod, max_tokens: u64) {
    save_cap(fx, BudgetScope::Project(fx.project), period, max_tokens).await;
}

async fn save_cap(fx: &fx::Fx, scope: BudgetScope, period: BudgetPeriod, max_tokens: u64) {
    fx.usage
        .save_budget(
            ProjectScope::Owner,
            BudgetInput {
                id: None,
                scope,
                period,
                max_tokens,
            },
        )
        .await
        .expect("budget");
}

#[tokio::test]
async fn summary_includes_output_bytes_for_its_window() {
    let fx = fixture().await;
    let repo = std::sync::Arc::new(kas_app::testing::FakeOutputBytesRepo::new());
    fx.usage.bind_output_bytes(
        std::sync::Arc::clone(&repo) as std::sync::Arc<dyn kas_app::ports::OutputBytesRepo>
    );
    let run = kas_app::ports::OutputRunRef {
        run: kas_domain::CommandId::from_uuid(uuid::Uuid::from_u128(44)),
        project: fx.project,
        agent: None,
        at: fx.clock.now(),
    };
    repo.set_raw(&run, 80).await.expect("raw");
    repo.add_delivered(&run, 20).await.expect("delivered");
    let summary = fx
        .usage
        .summary(
            ProjectScope::Owner,
            Some(fx.project),
            kas_domain::UsageWindow::Today,
            kas_domain::UsageGroup::Agent,
        )
        .await
        .expect("summary");
    assert_eq!(summary.output.raw_bytes, 80);
    assert_eq!(summary.output.delivered_bytes, 20);
}

async fn append_usage(fx: &fx::Fx, agent: kas_domain::AgentId, billed: u64) {
    fx.deps
        .event_log
        .append(
            agent,
            fx.clock.now(),
            AgentEventKind::Usage {
                usage: tokens(billed),
            },
        )
        .await
        .expect("event");
}
