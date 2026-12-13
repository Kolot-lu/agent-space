use super::*;

async fn start_logged_provider(
    provider: &str,
    model: &str,
) -> (Arc<dyn AgentSession>, tempfile::NamedTempFile) {
    let config_log = tempfile::NamedTempFile::new().expect("config log");
    let mut env = std::collections::BTreeMap::new();
    env.insert(
        "FAKE_ACP_SCRIPT".to_owned(),
        script_path("basic.json").display().to_string(),
    );
    env.insert(
        "FAKE_ACP_CONFIG_LOG".to_owned(),
        config_log.path().display().to_string(),
    );
    let profile = kas_providers::ProviderProfile::new(
        ProviderId::new(provider).expect("provider id"),
        fake_bin(),
        Vec::new(),
        env,
    );
    let mut registry = kas_providers::ProviderRegistry::new();
    registry.insert(profile);
    let connector = AcpConnector::new(registry);
    let sink = RecordingSink::new();
    let mut spec = launch_spec();
    spec.model.provider = ProviderId::new(provider).expect("provider id");
    spec.model.model = ModelId::new(model).expect("model");
    spec.permission_mode = PermissionMode::Manual;
    let session = connector
        .start(spec, Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start session");
    (session, config_log)
}

#[tokio::test]
async fn set_permission_mode_sends_claude_mode_config() {
    let (session, config_log) = start_logged_provider("claude", "haiku").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    session
        .set_permission_mode(PermissionMode::Auto)
        .await
        .expect("set mode");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let log = std::fs::read_to_string(config_log.path()).expect("read config log");
    let mode_lines: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("\"configId\":\"mode\""))
        .collect();
    assert!(
        mode_lines
            .iter()
            .any(|line| line.contains("\"value\":\"auto\"")),
        "expected mode=auto in config log, got:\n{log}"
    );
    assert!(
        mode_lines
            .iter()
            .any(|line| line.contains("\"value\":\"default\"")),
        "expected initial mode=default from Manual spawn, got:\n{log}"
    );
    session.close().await.expect("close");
}

#[tokio::test]
async fn set_permission_mode_sends_cursor_mode_config() {
    let (session, config_log) = start_logged_provider("cursor", "default").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    session
        .set_permission_mode(PermissionMode::AcceptEdits)
        .await
        .expect("set mode");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let log = std::fs::read_to_string(config_log.path()).expect("read config log");
    assert!(
        log.lines().any(|line| {
            line.contains("\"configId\":\"mode\"") && line.contains("\"value\":\"agent\"")
        }),
        "expected mode=agent for Cursor AcceptEdits, got:\n{log}"
    );
    session.close().await.expect("close");
}
