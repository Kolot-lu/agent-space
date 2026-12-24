use super::*;

/// Starts `provider`/`model` with `effort` and returns the `session/set_config_option` log.
async fn config_log_after_start(provider: &str, model: &str, effort: Option<&str>) -> String {
    let (connector, config_log) = logged_fake_connector(provider, "basic.json", &[]);
    let mut spec = logged_spec(provider, model);
    spec.model.reasoning_effort =
        effort.map(|value| kas_domain::ReasoningEffort::new(value).expect("effort"));
    let session = connector
        .start(spec, RecordingSink::new() as Arc<dyn EventSink>)
        .await
        .expect("start session");
    let log = std::fs::read_to_string(config_log.path()).expect("read config log");
    session.close().await.expect("close");
    log
}

fn config_ids(log: &str) -> Vec<String> {
    log.lines()
        .map(|line| {
            let value: serde_json::Value = serde_json::from_str(line).expect("json line");
            format!(
                "{}={}",
                value["configId"].as_str().expect("configId"),
                value["value"].as_str().expect("value")
            )
        })
        .collect()
}

#[tokio::test]
async fn claude_start_sends_effort_after_model_and_mode() {
    let log = config_log_after_start("claude", "opus", Some("xhigh")).await;
    assert_eq!(
        config_ids(&log),
        ["model=opus", "mode=default", "effort=xhigh"],
        "{log}"
    );
}

#[tokio::test]
async fn claude_start_without_effort_sends_none() {
    let log = config_log_after_start("claude", "opus", None).await;
    assert_eq!(config_ids(&log), ["model=opus", "mode=default"], "{log}");
}

#[tokio::test]
async fn cursor_start_ignores_effort_it_has_no_option_for() {
    let log = config_log_after_start("cursor", "default", Some("high")).await;
    assert_eq!(config_ids(&log), ["model=default[]", "mode=ask"], "{log}");
}
