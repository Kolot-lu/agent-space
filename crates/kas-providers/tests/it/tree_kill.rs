//! Provider processes die with their whole tree (agent CLI plus everything it started).

#[cfg(unix)]
use crate::fake_session::script_path;
use crate::fake_session::{fake_bin, launch_spec, start_on};
use kas_app::{
    ProcessSpawner, RunningProcess,
    testing::{FakeProcessScript, FakeProcessSpawner},
};
use kas_providers::{CliProviderAuth, HeadlessConnector, ProviderRegistry};
use std::sync::Arc;
use std::time::Duration;

/// Tree-kill grace (2 s) plus slack for SIGKILL delivery and orphan reaping.
#[cfg(unix)]
const GONE_WITHIN: Duration = Duration::from_secs(5);

#[cfg(unix)]
#[tokio::test]
async fn closing_an_acp_session_kills_agent_and_term_ignoring_grandchild() {
    let dir = tempfile::tempdir().expect("tempdir");
    let pid_file = dir.path().join("sleeper.pid");
    let connector = crate::common::fake_connector()
        .with_fake_script(script_path("basic.json"))
        .expect("script");
    let mut spec = launch_spec();
    spec.extra_env
        .insert("FAKE_ACP_SLEEPER_PID_FILE", pid_file.display().to_string());
    let (session, _sink) = start_on(&connector, spec).await;
    let agent = session.process_id().expect("agent pid");
    let sleeper = crate::common::read_sleeper_pid(&pid_file).await;
    assert!(crate::common::pid_alive(agent) && crate::common::pid_alive(sleeper));

    session.close().await.expect("close");

    crate::common::assert_gone(agent, GONE_WITHIN).await;
    crate::common::assert_gone(sleeper, GONE_WITHIN).await;
}

#[tokio::test]
async fn headless_cancel_kills_the_turn_process_tree() {
    let spawner = Arc::new(FakeProcessSpawner::new());
    spawner.push_script(FakeProcessScript::hanging(41));
    let profile = kas_providers::ProviderProfile::new(
        kas_domain::ProviderId::new("fake").expect("id"),
        fake_bin(),
        Vec::new(),
        std::collections::BTreeMap::new(),
    )
    .with_headless(Some(fake_bin()), vec!["-p".to_owned()]);
    let mut registry =
        ProviderRegistry::new().with_spawner(Arc::clone(&spawner) as Arc<dyn ProcessSpawner>);
    registry.insert(profile);
    let (session, _sink) = start_on(&HeadlessConnector::new(registry), launch_spec()).await;
    let turn = {
        let session = Arc::clone(&session);
        tokio::spawn(async move { session.prompt(kas_app::PromptInput::text("hi")).await })
    };
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while session.process_id().is_none() {
        assert!(tokio::time::Instant::now() < deadline, "turn never started");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    session.cancel().await.expect("cancel");
    let process = spawner.spawned().pop().expect("spawned");
    assert!(process.was_killed());
    assert_eq!(process.pid(), Some(41));
    turn.abort();
}

#[tokio::test]
async fn sign_in_cancel_kills_the_login_tree() {
    let spawner = Arc::new(FakeProcessSpawner::new());
    spawner.push_script(FakeProcessScript::hanging(42));
    let auth = CliProviderAuth::new(Arc::clone(&spawner) as Arc<dyn ProcessSpawner>)
        .with_url_wait(Duration::from_secs(10));
    let cancel = kas_app::CancelFlag::new();
    let provider = kas_domain::ProviderId::new("claude").expect("id");
    let pending = {
        let cancel = cancel.clone();
        tokio::spawn(async move {
            kas_app::ProviderAuth::start_sign_in(
                &auth,
                &provider,
                std::path::Path::new("claude"),
                cancel,
            )
            .await
        })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    cancel.cancel();
    let err = pending.await.expect("join").expect_err("cancelled");
    assert!(err.to_string().contains("cancelled"), "{err}");
    assert!(spawner.spawned()[0].was_killed());
    assert_eq!(spawner.specs()[0].output, kas_app::OutputMode::Merged);
}
