use super::*;
use std::path::PathBuf;

#[tokio::test]
async fn api_key_set_and_clear_changes_state_without_leaking() {
    let fixture = fixture();
    let claude = provider("claude");
    let path = PathBuf::from("/opt/kas/claude");
    fixture
        .setup
        .set_found(vec![(path.clone(), BinarySource::UserInstall)]);
    fixture
        .service
        .use_binary(&claude, path)
        .await
        .expect("choose");
    let key = SecretValue::new("placeholder-api-key").expect("key");
    let ready = fixture
        .service
        .set_api_key(&claude, key)
        .await
        .expect("set");
    assert_eq!(ready.state, ProviderSetupState::Ready);
    assert_eq!(ready.auth, Some(AuthMethod::ApiKey));
    let rendered = format!("{ready:?}");
    assert!(!rendered.contains("placeholder-api-key"));
    let events = fixture.bus.published();
    let changed = events.iter().any(|event| {
        matches!(
            event,
            AppEvent::ProviderStateChanged { status }
                if status.state == ProviderSetupState::Ready
                    && status.auth == Some(AuthMethod::ApiKey)
        )
    });
    assert!(changed);
    let event_debug = format!("{events:?}");
    assert!(!event_debug.contains("placeholder-api-key"));
    let stored = fixture
        .secrets
        .get(&SecretKey::provider_api_key(&claude))
        .expect("get");
    assert_eq!(
        stored.as_ref().map(SecretValue::expose),
        Some("placeholder-api-key")
    );
    assert_eq!(format!("{stored:?}"), "Some(***)");

    let cleared = fixture.service.clear_api_key(&claude).await.expect("clear");
    assert_eq!(cleared.state, ProviderSetupState::NeedsSignIn);
    assert!(cleared.auth.is_none());
}
