//! `ReviewerService` cases from the optional-reviewer contract.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::too_many_lines
)]

mod fx;
mod teardown;

use fx::{
    complete, complete_args, enable, finish_turn, fixture, mark_ready, reviewer_id, spawn_worker,
    started_for, wait_running,
};
use kas_app::{AppError, BudgetInput, ProjectScope, ReviewSubmit, UsageRepo};
use kas_domain::{
    AgentId, BudgetPeriod, BudgetScope, FindingSeverity, MessageKind, ReviewFinding, ReviewState,
    ReviewVerdict, RoleName, TaskCommand, TaskId, TokenUsage, UsageEntry,
};

async fn running_review() -> (fx::Fx, TaskId, AgentId) {
    let fx = fixture().await;
    enable(&fx).await;
    let task = complete(&fx).await;
    let record = wait_running(&fx, task).await;
    (fx, task, reviewer_id(&record))
}

async fn latest(fx: &fx::Fx, task: TaskId) -> kas_domain::TaskReviewRecord {
    fx.reviewer
        .latest_for_task(task)
        .await
        .expect("latest")
        .expect("record")
}

#[tokio::test]
async fn disabled_reviewer_writes_no_record() {
    let fx = fixture().await;
    let task = complete(&fx).await;
    assert!(
        fx.reviewer
            .latest_for_task(task)
            .await
            .expect("latest")
            .is_none()
    );
}

#[tokio::test]
async fn enabled_reviewer_starts_one_running_review() {
    let (fx, _task, reviewer) = running_review().await;
    let session = fx.connector.session(reviewer).expect("session");
    assert_eq!(session.record().prompts.len(), 1);
    assert!(session.record().prompts[0].contains("submit_review"));
}

#[tokio::test]
async fn second_task_waits_until_the_first_is_submitted() {
    let (fx, _first, reviewer) = running_review().await;
    let other = spawn_worker(&fx, "hand2").await;
    let second = started_for(&fx, other, "next").await;
    fx.reports
        .complete_task(other, complete_args())
        .await
        .expect("second");
    assert!(matches!(
        latest(&fx, second).await.state(),
        ReviewState::Pending
    ));
    fx.reviewer
        .submit(
            reviewer,
            ReviewSubmit {
                verdict: ReviewVerdict::Approve,
                summary: "looks fine".into(),
                findings: Vec::new(),
            },
        )
        .await
        .expect("submit");
    finish_turn(&fx, reviewer).await;
    fx.reviewer.pump(fx.project).await.expect("pump");
    assert_eq!(reviewer_id(&wait_running(&fx, second).await), reviewer);
}

#[tokio::test]
async fn submit_from_the_wrong_agent_is_refused() {
    let (fx, _task, _reviewer) = running_review().await;
    let err = fx
        .reviewer
        .submit(
            fx.worker,
            ReviewSubmit {
                verdict: ReviewVerdict::Approve,
                summary: "nope".into(),
                findings: Vec::new(),
            },
        )
        .await
        .expect_err("wrong agent");
    assert!(matches!(err, AppError::Validation(_)));
}

#[tokio::test]
async fn submit_delivers_findings_and_pumps_the_next_review() {
    let (fx, task, reviewer) = running_review().await;
    fx.reviewer
        .submit(
            reviewer,
            ReviewSubmit {
                verdict: ReviewVerdict::RequestChanges,
                summary: "needs a test".into(),
                findings: vec![
                    ReviewFinding::new(
                        FindingSeverity::Major,
                        Some("src/lib.rs".into()),
                        Some(3),
                        "missing assertion",
                    )
                    .expect("finding"),
                ],
            },
        )
        .await
        .expect("submit");
    assert!(matches!(
        latest(&fx, task).await.state(),
        ReviewState::Done {
            verdict: ReviewVerdict::RequestChanges
        }
    ));
    let inbox = fx
        .mailbox
        .inbox(fx.coordinator, false)
        .await
        .expect("inbox");
    assert!(
        inbox
            .iter()
            .any(|msg| msg.kind() == MessageKind::Handoff && msg.subject() == "task-review")
    );
    let feed = fx
        .reports
        .list_feed(fx.project, None, 20)
        .await
        .expect("feed");
    assert!(
        feed.iter()
            .any(|row| row.text().contains("Reviewer request_changes"))
    );
}

#[tokio::test]
async fn token_approve_is_refused_while_review_is_open_owner_cancels() {
    let (fx, task, _reviewer) = running_review().await;
    let err = fx
        .review
        .approve(ProjectScope::Project(fx.project), task)
        .await
        .expect_err("token");
    assert!(matches!(err, AppError::Validation(text) if text == "review in progress"));
    fx.review
        .approve(ProjectScope::Owner, task)
        .await
        .expect("owner");
    assert!(matches!(
        latest(&fx, task).await.state(),
        ReviewState::Cancelled
    ));
}

#[tokio::test]
async fn token_send_back_is_refused_while_review_is_open() {
    let (fx, task, _reviewer) = running_review().await;
    let err = fx
        .review
        .send_back(ProjectScope::Project(fx.project), task, "please fix".into())
        .await
        .expect_err("token");
    assert!(matches!(err, AppError::Validation(text) if text == "review in progress"));
}

#[tokio::test]
async fn leaving_review_cancels_the_open_record() {
    let (fx, task, _reviewer) = running_review().await;
    fx.tasks
        .apply(ProjectScope::Owner, task, TaskCommand::Block)
        .await
        .expect("block");
    assert!(matches!(
        latest(&fx, task).await.state(),
        ReviewState::Cancelled
    ));
}

#[tokio::test]
async fn budget_refusal_keeps_the_review_pending_and_posts_one_feed_line() {
    let fx = fixture().await;
    enable(&fx).await;
    fx.usage
        .save_budget(
            ProjectScope::Owner,
            BudgetInput {
                id: None,
                scope: BudgetScope::Project(fx.project),
                period: BudgetPeriod::Total,
                max_tokens: 1,
            },
        )
        .await
        .expect("budget");
    fx.usage_repo
        .append(&UsageEntry::new(
            fx.deps.clock.now(),
            fx.project,
            fx.worker,
            None,
            RoleName::new("core").expect("role"),
            (
                kas_domain::ProviderId::new("claude").expect("provider"),
                "opus".into(),
            ),
            TokenUsage {
                input: 1,
                output: 0,
                cache_read: 0,
                cache_write: 0,
            },
        ))
        .await
        .expect("usage");
    let task = complete(&fx).await;
    assert!(matches!(
        latest(&fx, task).await.state(),
        ReviewState::Pending
    ));
    let feed = fx
        .reports
        .list_feed(fx.project, None, 20)
        .await
        .expect("feed");
    assert_eq!(
        feed.iter()
            .filter(|row| row.text().contains("Reviewer spawn refused by budget"))
            .count(),
        1
    );
}

#[tokio::test]
async fn suggested_reviewer_uses_a_different_provider_when_one_is_configured() {
    let (fx, _task, reviewer) = running_review().await;
    let agent = fx
        .agents
        .get(ProjectScope::Owner, reviewer)
        .await
        .expect("agent");
    assert_eq!(agent.model().provider.as_str(), "fake");
}

#[tokio::test]
async fn suggested_reviewer_skips_a_provider_that_is_not_ready() {
    let fx = fixture().await;
    fx.connector
        .allow_model("codex", "gpt", &[], true)
        .expect("codex");
    fx.connector
        .allow_model("cursor", "composer", &[], true)
        .expect("cursor");
    mark_ready(&fx, &["codex"]).await;
    enable(&fx).await;
    let task = complete(&fx).await;
    let record = wait_running(&fx, task).await;
    let agent = fx
        .agents
        .get(ProjectScope::Owner, reviewer_id(&record))
        .await
        .expect("agent");
    assert_eq!(agent.model().provider.as_str(), "codex");
}
