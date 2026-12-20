//! Value leak checks and project-delete vault cleanup.

use super::support::{LEAK, events_debug, fixture, new_secret, remove_fixture, secret_value};
use kas_app::ports::SecretStore;
use kas_app::{AppEvent, ProjectScope};
use kas_domain::SecretScope;

#[tokio::test]
async fn value_never_appears_in_event_debug_or_errors() {
    let fx = fixture().await;
    let created = fx
        .service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "LEAK_CHECK"),
            secret_value(LEAK),
        )
        .await
        .expect("create");
    let err = fx
        .service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "LEAK_CHECK"),
            secret_value(LEAK),
        )
        .await
        .expect_err("duplicate");
    let debug = events_debug(&fx.bus);
    assert!(!debug.contains(LEAK));
    assert!(!format!("{err:?}").contains(LEAK));
    assert!(!format!("{err}").contains(LEAK));
    assert!(!format!("{created:?}").contains(LEAK));
    fx.service
        .update(
            ProjectScope::Owner,
            created.id(),
            None,
            Some(secret_value(LEAK)),
        )
        .await
        .expect("update");
    assert!(!events_debug(&fx.bus).contains(LEAK));
}

#[tokio::test]
async fn coordinator_remove_project_purges_vault_values() {
    let fx = remove_fixture().await;
    let created = fx
        .secrets
        .create(
            fx.project.id(),
            new_secret(SecretScope::Project, "default", "REMOVE_ME"),
            secret_value(LEAK),
        )
        .await
        .expect("create");
    fx.coordinator
        .remove_project(fx.project.id())
        .await
        .expect("remove");
    assert!(fx.store.get(&created.key()).expect("vault").is_none());
    assert!(matches!(
        kas_app::ports::ProjectRepo::get(fx.deps.projects.as_ref(), fx.project.id()).await,
        Ok(None)
    ));
    assert!(
        !fx.bus
            .published()
            .iter()
            .any(|event| format!("{event:?}").contains(LEAK))
    );
    let _ = AppEvent::SecretsChanged {
        project: fx.project.id(),
    };
}
