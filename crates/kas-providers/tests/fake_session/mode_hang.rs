use super::*;

async fn start_claude_with_script(
    script: &str,
) -> (
    Arc<dyn AgentSession>,
    Arc<RecordingSink>,
    tempfile::NamedTempFile,
) {
    let config_log = tempfile::NamedTempFile::new().expect("config log");
    let mut env = std::collections::BTreeMap::new();
    env.insert(
        "FAKE_ACP_SCRIPT".to_owned(),
        script_path(script).display().to_string(),
    );
    env.insert(
        "FAKE_ACP_CONFIG_LOG".to_owned(),
        config_log.path().display().to_string(),
    );
    let profile = kas_providers::ProviderProfile::new(
        ProviderId::new("claude").expect("provider id"),
        fake_bin(),
        Vec::new(),
        env,
    );
    let mut registry = kas_providers::ProviderRegistry::new();
    registry.insert(profile);
    let connector = AcpConnector::new(registry);
    let sink = RecordingSink::new();
    let mut spec = launch_spec();
    spec.model.provider = ProviderId::new("claude").expect("provider id");
    spec.model.model = ModelId::new("haiku").expect("model");
    spec.permission_mode = PermissionMode::Manual;
    let session = connector
        .start(spec, Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start session");
    (session, sink, config_log)
}

#[tokio::test]
async fn set_permission_mode_returns_while_set_config_hangs() {
    let (session, sink, _log) = start_claude_with_script("hang-set-config.json").await;
    session
        .prompt(PromptInput {
            text: "please edit the file".into(),
        })
        .await
        .expect("prompt");
    let (request_id, _prompt) = sink.pop_permission().await.expect("permission");

    let started = tokio::time::Instant::now();
    session
        .set_permission_mode(PermissionMode::Auto)
        .await
        .expect("set mode");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "set_permission_mode must not wait on a hung set_config_option"
    );

    session
        .answer_permission(request_id, "allow-once")
        .await
        .expect("answer while set_config is hung");
    let events = wait_for_text_and_end_turn(&sink, "done").await;
    assert!(has_assistant_text(&events, "done"), "events: {events:?}");
    session.close().await.expect("close");
}
