//! A seeded token must not reach events, links, notes, tasks or errors.

use super::support::{TOKEN, all_links, approve, forge_fx, notes, other_tasks, review_task};
use kas_app::AppError;
use kas_app::ports::{ForgeIssue, ForgeThread, PushOutcome};
use kas_domain::PrState;
use time::OffsetDateTime;

#[tokio::test]
async fn token_never_leaves_the_service() {
    let fx = forge_fx().await;
    let task = review_task(&fx).await;
    // Forge texts that echo the token: an issue, a thread, a CI log, a merge reason.
    fx.forge.add_issue(ForgeIssue {
        number: 9,
        title: format!("title {TOKEN}"),
        body: format!("body {TOKEN}"),
        labels: vec!["kas".into()],
        state: PrState::Open,
        url: "https://forge.example/acme/widget/issues/9".into(),
        updated_at: OffsetDateTime::UNIX_EPOCH,
    });
    approve(&fx, &task).await;
    fx.fx.workspace.push_push_outcome(Ok(PushOutcome::Rejected {
        reason: format!("rejected, token {TOKEN}"),
    }));
    let _ = approve_again(&fx, &task).await;
    fx.forge.set_threads(
        8,
        vec![ForgeThread {
            id: "t1".into(),
            resolved: false,
            path: None,
            line: None,
            body: format!("remove {TOKEN}"),
            author: "octo-user".into(),
            url: "https://forge.example/thread/t1".into(),
        }],
    );
    fx.forge
        .set_log("job-1", format!("error: login with {TOKEN} failed"));
    let mut ci = kas_app::testing::sample_ci();
    ci.checks[0].url = None;
    fx.forge.set_ci("def456", ci);
    fx.forge
        .set_merge(kas_app::ports::MergeResult::NotMergeable {
            reason: format!("blocked for {TOKEN}"),
        });
    fx.svc.sync_now(fx.fx.project).await.expect("sync");
    fx.forge
        .fail_times(1, AppError::Runtime(format!("down, token={TOKEN}")));
    let err = fx.svc.sync_now(fx.fx.project).await.expect_err("fails");
    assert!(!err.to_string().contains(TOKEN), "error leaks: {err}");
    let seen = [
        format!("{:?}", fx.fx.bus.published()),
        format!("{:?}", all_links(&fx).await),
        format!("{:?}", other_tasks(&fx, None).await),
        notes(&fx).await.join("\n"),
    ];
    for text in seen {
        assert!(
            !text.contains(TOKEN),
            "token found in: {}",
            &text[..text.len().min(300)]
        );
    }
    assert!(format!("{:?}", fx.fx.bus.published()).contains("ForgeChanged"));
}

async fn approve_again(
    fx: &super::support::ForgeFx,
    task: &kas_domain::Task,
) -> kas_app::ApproveOutcome {
    approve(fx, task).await
}
