use super::*;
use kas_app::testing::LockedSecretStore;
use std::sync::Mutex;

/// Fixture whose secret store is locked until the test answers the "prompt".
fn locked_fixture() -> (Fixture, Arc<LockedSecretStore>) {
    let slot: Arc<Mutex<Option<Arc<LockedSecretStore>>>> = Arc::default();
    let keep = Arc::clone(&slot);
    let fixture = fixture_with(move |secrets| {
        let locked = Arc::new(LockedSecretStore::over(secrets as Arc<dyn SecretStore>));
        *keep.lock().unwrap() = Some(Arc::clone(&locked));
        locked as Arc<dyn SecretStore>
    });
    let locked = slot.lock().unwrap().take().expect("locked store");
    (fixture, locked)
}

#[tokio::test]
async fn statuses_answer_while_the_vault_is_locked_then_settle() {
    let (fixture, vault) = locked_fixture();
    let claude = provider("claude");
    choose_binary(&fixture, &claude).await;
    fixture
        .secrets
        .set(
            &SecretKey::provider_api_key(&claude),
            SecretValue::new("placeholder-api-key").expect("key"),
        )
        .expect("seed");

    let statuses = tokio::time::timeout(Duration::from_secs(2), fixture.service.status_all())
        .await
        .expect("never waits for the vault")
        .expect("statuses");
    let first = statuses
        .iter()
        .find(|status| status.provider == claude)
        .expect("claude");
    assert_eq!(first.state, ProviderSetupState::NeedsSignIn);
    assert!(first.checking, "API key not known yet");
    assert_eq!(statuses.len(), 2, "every available provider is listed");

    vault.answer();
    fixture.service.vault_opened().await;
    let settled = fixture.service.status(&claude).await.expect("status");
    assert_eq!(settled.state, ProviderSetupState::Ready);
    assert!(!settled.checking);
    let published = fixture.bus.published().iter().any(|event| {
        matches!(
            event,
            AppEvent::ProviderStateChanged { status }
                if status.provider == claude && status.state == ProviderSetupState::Ready
        )
    });
    assert!(published, "cards settle through the push event");
}
