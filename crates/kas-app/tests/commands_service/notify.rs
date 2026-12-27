//! Result / spawn-fail notify and progress throttle.

use super::support::{
    await_deliveries, await_status, fixture, quick_script, run_heavy, seed_idle_agent,
};
use kas_app::testing::FakeProcessScript;
use kas_app::{AppEvent, ProjectScope, result_prompt};
use kas_domain::{CommandStatus, WaitMode};
use std::time::Duration;

#[tokio::test]
async fn spawn_failure_fails_and_notifies() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "w2").await;
    // No script queued → spawn fails.
    let run = run_heavy(&fx, Some(agent.id()), WaitMode::Notify).await;
    let run = await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    assert!(matches!(run.status(), CommandStatus::Failed { .. }));
    await_deliveries(&fx, 1).await;
    assert_eq!(fx.deliverer.recorded().len(), 1);
}

#[tokio::test]
async fn notify_fires_once_with_result_body() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "w3").await;
    fx.runner.push_script(quick_script(
        vec!["line a", "line b", "progress 1 0 0 1"],
        101,
    ));
    fx.clock.advance(Duration::from_secs(1));
    let run = run_heavy(&fx, Some(agent.id()), WaitMode::Notify).await;
    let run = await_status(&fx.service, run.id(), |s| {
        matches!(s, CommandStatus::Exited { .. })
    })
    .await;
    await_deliveries(&fx, 1).await;
    let body = &fx.deliverer.recorded()[0].1;
    let tail = fx
        .service
        .output(ProjectScope::Owner, run.id(), 12)
        .unwrap();
    let expected = result_prompt(&run, &[], &[], &tail, tail.len() as u64);
    assert_eq!(body, &expected);
    assert!(body.len() <= kas_domain::DIGEST_BUDGET);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(fx.deliverer.recorded().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn progress_throttled_and_output_tail() {
    let fx = fixture().await;
    let lines: Vec<String> = (0..30)
        .map(|i| {
            if i % 5 == 0 {
                format!("progress {i} 0 0 30")
            } else {
                format!("out {i}")
            }
        })
        .collect();
    fx.runner.push_script(FakeProcessScript {
        lines: lines.clone(),
        exit_code: 0,
        delay: Some(Duration::from_millis(50)),
        rss_bytes: Some(2048),
        pid: Some(3),
    });
    let run = run_heavy(&fx, None, WaitMode::Detached).await;
    let run = await_status(&fx.service, run.id(), |s| {
        matches!(s, CommandStatus::Exited { .. })
    })
    .await;
    let progress_events: Vec<_> = fx
        .bus
        .published()
        .into_iter()
        .filter_map(|event| match event {
            AppEvent::CommandSaved { run }
                if run.progress().is_some() && !run.status().is_finished() =>
            {
                Some(run)
            }
            _ => None,
        })
        .collect();
    // Six progress lines, one every 250 ms of the paused clock: the first is published,
    // and the next one a full second later.
    assert_eq!(progress_events.len(), 2, "{progress_events:?}");
    let tail = fx.service.output(ProjectScope::Owner, run.id(), 5).unwrap();
    assert_eq!(tail.len(), 5);
    assert_eq!(tail.last().map(String::as_str), Some("out 29"));
}
