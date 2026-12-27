//! [`NotifyService`] tests on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use kas_app::{AppEvent, NoticeKind};
use kas_domain::autonomy::StopReason;
use kas_domain::{AutonomyState, PermissionOptionKind, ReportOutcome};
use std::time::Duration;
use support::{Fixture, fixture};

const SECRET: &str = "sk_live_abcdefghij1234567890";
const PATH: &str = "/Users/someone/work/app/.env";

#[tokio::test]
async fn escalated_question_notifies_without_its_text() {
    let fx = fixture().await;
    let question = fx
        .escalated_question(&format!("Use {SECRET} from {PATH}? ```rm -rf /```"))
        .await;
    let notice = fx
        .raise(AppEvent::QuestionsForUser {
            project: fx.project,
            agent: fx.agent,
            first: question,
            count: 1,
        })
        .await
        .expect("notice");
    assert_eq!(notice.kind, NoticeKind::NeedsInput);
    assert_eq!(notice.question, Some(question));
    assert_eq!(notice.agent, Some(fx.agent));
    assert_eq!(notice.title, "builder has a question for you");
    for text in [&notice.title, &notice.body] {
        assert!(text.chars().count() <= 120);
        assert!(!text.contains(SECRET) && !text.contains(PATH) && !text.contains("```"));
    }
    assert_eq!(fx.channel.seen().len(), 1);
}

#[tokio::test]
async fn a_changed_question_alone_does_not_notify() {
    let fx = fixture().await;
    let question = fx.escalated_question("What next?").await;
    let event = AppEvent::QuestionChanged {
        project: fx.project,
        question,
    };
    assert!(fx.raise(event).await.is_none());
}

#[tokio::test]
async fn one_call_with_several_questions_is_one_notice() {
    let fx = fixture().await;
    let first = fx.escalated_question("Which store?").await;
    let notice = fx
        .raise(AppEvent::QuestionsForUser {
            project: fx.project,
            agent: fx.agent,
            first,
            count: 3,
        })
        .await
        .expect("notice");
    assert_eq!(notice.title, "builder has 3 questions for you");
    assert_eq!(notice.question, Some(first));
}

#[tokio::test]
async fn pending_permission_notifies_with_names_only() {
    let fx = fixture().await;
    let request = fx.permission(
        &format!("Run rm {PATH} --token {SECRET}"),
        PermissionOptionKind::AllowOnce,
    );
    let notice = fx
        .raise(AppEvent::PermissionSaved { request })
        .await
        .expect("notice");
    assert_eq!(notice.kind, NoticeKind::NeedsInput);
    assert_eq!(notice.title, "builder needs your approval");
    assert!(!notice.body.contains(SECRET) && !notice.body.contains(PATH));
}

#[tokio::test]
async fn reports_map_to_task_failed_and_task_done() {
    let fx = fixture().await;
    let failed = fx.report(ReportOutcome::Failed, 1);
    let notice = fx
        .raise(AppEvent::ReportCreated { report: failed })
        .await
        .expect("failed");
    assert_eq!(notice.kind, NoticeKind::TaskFailed);
    assert_eq!(notice.task, Some(fx.task));
    assert_eq!(notice.title, "Ship the export failed");

    // Task done is off by default.
    let done = fx.report(ReportOutcome::Completed, 2);
    assert!(
        fx.raise(AppEvent::ReportCreated {
            report: done.clone()
        })
        .await
        .is_none()
    );
    fx.service
        .set_event_switch(NoticeKind::TaskDone, true)
        .await
        .expect("switch");
    let notice = fx
        .raise(AppEvent::ReportCreated { report: done })
        .await
        .expect("done");
    assert_eq!(notice.kind, NoticeKind::TaskDone);
}

#[tokio::test]
async fn autonomy_stops_map_to_their_kinds() {
    let fx = fixture().await;
    let cases = [
        (StopReason::PlanFinished, Some(NoticeKind::PlanDone)),
        (
            StopReason::PhaseFinished {
                phase: kas_domain::PhaseId::from_uuid(uuid::Uuid::from_u128(9)),
            },
            Some(NoticeKind::PhaseDone),
        ),
        (
            StopReason::BudgetTokens { used: 10, limit: 5 },
            Some(NoticeKind::AutonomyStopped),
        ),
        (StopReason::UserPaused, None),
    ];
    for (offset, (reason, expected)) in cases.into_iter().enumerate() {
        let at = time::OffsetDateTime::UNIX_EPOCH
            + time::Duration::seconds(i64::try_from(offset).unwrap() + 1);
        fx.set_autonomy(AutonomyState::Stopped { reason, at }).await;
        let got = fx
            .raise(AppEvent::AutonomyChanged {
                project: fx.project,
            })
            .await;
        assert_eq!(got.map(|notice| notice.kind), expected);
    }
}

#[tokio::test]
async fn only_an_exceeded_budget_notifies() {
    let fx = fixture().await;
    let warning = fx
        .raise(AppEvent::UsageBudget {
            project: fx.project,
            status: fx.budget(85),
        })
        .await;
    assert!(warning.is_none());
    let exceeded = fx
        .raise(AppEvent::UsageBudget {
            project: fx.project,
            status: fx.budget(120),
        })
        .await
        .expect("exceeded");
    assert_eq!(exceeded.kind, NoticeKind::BudgetExceeded);
}

#[tokio::test]
async fn a_disabled_kind_produces_nothing_and_the_switch_persists() {
    let fx = fixture().await;
    fx.service
        .set_event_switch(NoticeKind::TaskFailed, false)
        .await
        .expect("switch");
    let failed = fx.report(ReportOutcome::Failed, 1);
    assert!(
        fx.raise(AppEvent::ReportCreated { report: failed })
            .await
            .is_none()
    );
    assert_eq!(fx.channel.seen().len(), 0);
    let reloaded = fx.reload().await;
    let switches = reloaded.event_switches();
    assert!(switches.contains(&(NoticeKind::TaskFailed, false)));
    assert!(switches.contains(&(NoticeKind::NeedsInput, true)));
    assert!(switches.contains(&(NoticeKind::TaskDone, false)));
}

#[tokio::test]
async fn the_same_item_notifies_once() {
    let fx = fixture().await;
    let report = fx.report(ReportOutcome::Failed, 1);
    let event = AppEvent::ReportCreated { report };
    assert!(fx.raise(event.clone()).await.is_some());
    assert!(fx.raise(event).await.is_none());
    assert_eq!(fx.channel.seen().len(), 1);
}

#[tokio::test]
async fn needs_input_bursts_fold_into_a_more_count() {
    let fx = fixture().await;
    let first = fx.permission("one", PermissionOptionKind::AllowOnce);
    let second = fx.permission("two", PermissionOptionKind::AllowOnce);
    let third = fx.permission("three", PermissionOptionKind::AllowOnce);
    assert!(
        fx.raise(AppEvent::PermissionSaved { request: first })
            .await
            .is_some()
    );
    assert!(
        fx.raise(AppEvent::PermissionSaved { request: second })
            .await
            .is_none()
    );
    assert!(
        fx.raise(AppEvent::PermissionSaved { request: third })
            .await
            .is_none()
    );
    fx.clock.advance(Duration::from_secs(31));
    let fourth = fx.permission("four", PermissionOptionKind::AllowOnce);
    let notice = fx
        .raise(AppEvent::PermissionSaved { request: fourth })
        .await
        .expect("after the gap");
    assert!(notice.body.ends_with("(+2 more)"), "{}", notice.body);
    assert!(notice.body.chars().count() <= 120);
}

#[tokio::test]
async fn a_failing_channel_does_not_stop_the_next_one() {
    let fx = Fixture::with_failing_channel().await;
    let report = fx.report(ReportOutcome::Failed, 1);
    let notice = fx.raise(AppEvent::ReportCreated { report }).await;
    assert!(notice.is_some());
    assert_eq!(fx.channel.seen().len(), 1);
}
