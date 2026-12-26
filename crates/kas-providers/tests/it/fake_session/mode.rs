use super::*;

#[tokio::test]
async fn set_permission_mode_sends_claude_mode_config() {
    let (session, _sink, config_log) = start_logged_fake("claude", "haiku", "basic.json").await;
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
    let (session, _sink, config_log) = start_logged_fake("cursor", "default", "basic.json").await;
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

#[tokio::test]
async fn set_model_sends_model_and_effort_config() {
    let (session, _sink, config_log) = start_logged_fake("claude", "haiku", "basic.json").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    session
        .set_model(&kas_domain::ModelChoice {
            provider: ProviderId::new("claude").expect("provider"),
            model: ModelId::new("opus").expect("model"),
            reasoning_effort: Some(kas_domain::ReasoningEffort::new("high").expect("effort")),
        })
        .await
        .expect("set model");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let log = std::fs::read_to_string(config_log.path()).expect("read config log");
    let last: Vec<&str> = log.lines().rev().take(2).collect();
    assert!(
        last.iter()
            .any(|line| line.contains("\"configId\":\"model\"")
                && line.contains("\"value\":\"opus\"")),
        "expected model=opus, got:\n{log}"
    );
    assert!(
        last.iter()
            .any(|line| line.contains("\"configId\":\"effort\"")
                && line.contains("\"value\":\"high\"")),
        "expected effort=high, got:\n{log}"
    );
    session.close().await.expect("close");
}

#[tokio::test]
async fn set_model_without_a_model_option_is_a_validation_error() {
    let (session, _sink, _log) = start_logged_fake("fake", "x", "basic.json").await;
    let err = session
        .set_model(&kas_domain::ModelChoice {
            provider: ProviderId::new("fake").expect("provider"),
            model: ModelId::new("y").expect("model"),
            reasoning_effort: None,
        })
        .await
        .expect_err("no model option");
    assert!(matches!(err, kas_app::AppError::Validation(_)), "{err:?}");
    session.close().await.expect("close");
}
