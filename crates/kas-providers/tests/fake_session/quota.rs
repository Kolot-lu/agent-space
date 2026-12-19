use super::*;

#[tokio::test]
async fn fake_session_with_quota_reports_account_usage() {
    let (session, sink, _) = start_session("quota.json").await;
    let usages = sink.wait_for_usage(Duration::from_secs(5)).await;
    assert!(
        !usages.is_empty(),
        "expected at least one account-usage snapshot"
    );
    let usage = &usages[0];
    assert_eq!(usage.provider.as_str(), "fake");
    let kinds: Vec<_> = usage.pools[0]
        .meters
        .iter()
        .map(|meter| meter.kind)
        .collect();
    assert!(kinds.contains(&UsageMeterKind::Window5h));
    assert!(kinds.contains(&UsageMeterKind::Weekly));
    session.close().await.expect("close");
}

#[tokio::test]
async fn fake_session_without_quota_skips_usage_and_status() {
    let quota_log = tempfile::NamedTempFile::new().expect("quota log");
    let mut spec = launch_spec();
    spec.extra_env
        .insert("FAKE_ACP_QUOTA_LOG", quota_log.path().display().to_string());
    spec.extra_env.insert(
        "FAKE_ACP_SCRIPT",
        script_path("basic.json").display().to_string(),
    );
    let connector = AcpConnector::fake(fake_bin()).expect("fake connector");
    let sink = RecordingSink::new();
    let session = connector
        .start(spec, Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start session");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(sink.usages().await.len(), 0);
    let log = std::fs::read_to_string(quota_log.path()).unwrap_or_default();
    assert_eq!(
        log, "",
        "quota/status must not be requested without the capability"
    );
    session.close().await.expect("close");
}

#[tokio::test]
async fn hung_quota_status_does_not_block_session() {
    let started = tokio::time::timeout(Duration::from_secs(5), start_session("quota-hang.json"))
        .await
        .expect("session start must not wait on quota/status");
    let (session, sink, _) = started;
    session
        .prompt(PromptInput::text("say hello please"))
        .await
        .expect("prompt");
    let events = wait_for_text_and_end_turn(&sink, "hi").await;
    assert!(has_assistant_text(&events, "hi"), "events: {events:?}");
    session.close().await.expect("close");
}
