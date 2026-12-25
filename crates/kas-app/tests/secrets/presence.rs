//! Reveal, rotate, one-shot grants and audit filters.

use super::support::{fixture, name, new_secret, secret_value};
use kas_app::ports::SecretStore;
use kas_app::testing::{FakeUserPresence, save_named_agent};
use kas_app::{AppError, ProjectScope, SecretOutcome, SecretRequest};
use kas_domain::{
    AgentKind, RoleFilter, RoleName, SecretEnv, SecretScope, SecretUseOutcome, SecretValue,
};
use std::sync::Arc;

const VALUE: &str = "s3cr3t-value-for-tests";
const ROTATED: &str = "s3cr3t-rotated-value";

async fn plant(fx: &super::support::Fx) -> kas_domain::Secret {
    fx.service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "API_TOKEN"),
            secret_value(VALUE),
        )
        .await
        .expect("create")
}

fn request(fx: &super::support::Fx, agent: Option<kas_domain::AgentId>) -> SecretRequest {
    SecretRequest {
        project: fx.project,
        agent,
        names: vec![name("API_TOKEN")],
        env: Some(SecretEnv::default_env()),
        repo: None,
        cwd: None,
        command: Some("echo hi".into()),
    }
}

#[tokio::test]
async fn reveal_requires_presence_and_never_publishes_the_value() {
    let fx = fixture().await;
    let secret = plant(&fx).await;
    let unavailable = fx
        .service
        .reveal(ProjectScope::Project(fx.project), secret.id())
        .await
        .expect_err("default presence");
    assert!(
        matches!(unavailable, AppError::Validation(ref msg) if msg.contains("no way to confirm")),
        "{unavailable}"
    );

    let refused = fx
        .service
        .clone()
        .with_presence(Arc::new(FakeUserPresence::refuse()));
    let err = refused
        .reveal(ProjectScope::Project(fx.project), secret.id())
        .await
        .expect_err("refused");
    assert!(
        matches!(err, AppError::Validation(ref msg) if msg.contains("cancelled")),
        "{err}"
    );

    let allowed = fx
        .service
        .clone()
        .with_presence(Arc::new(FakeUserPresence::allow()));
    let value = allowed
        .reveal(ProjectScope::Project(fx.project), secret.id())
        .await
        .expect("reveal");
    assert_eq!(value.expose(), VALUE);
    let events = format!("{:?}", fx.bus.published());
    assert!(!events.contains(VALUE), "{events}");
}

#[tokio::test]
async fn rotate_replaces_the_vault_value() {
    let fx = fixture().await;
    let secret = plant(&fx).await;
    fx.service
        .rotate(
            ProjectScope::Project(fx.project),
            secret.id(),
            SecretValue::new(ROTATED).expect("value"),
        )
        .await
        .expect("rotate");
    let stored = fx.store.get(&secret.key()).expect("vault").expect("value");
    assert_eq!(stored.expose(), ROTATED);
}

#[tokio::test]
async fn allow_once_grants_the_next_resolve_only() {
    let fx = fixture().await;
    let agent = save_named_agent(&fx.deps, fx.project, "core-bot", AgentKind::Worker).await;
    let mut new = new_secret(SecretScope::Project, "default", "API_TOKEN");
    new.roles = Some(RoleFilter::Roles(vec![
        RoleName::new("lead").expect("role"),
    ]));
    let secret = fx
        .service
        .create(fx.project, new, secret_value(VALUE))
        .await
        .expect("create");
    fx.service
        .allow_once(fx.project, agent, secret.id())
        .await
        .expect("allow");
    match fx
        .service
        .resolve(request(&fx, Some(agent)))
        .await
        .expect("first")
    {
        SecretOutcome::Ready(_) => {}
        SecretOutcome::NotGranted { .. } => panic!("expected Ready"),
    }
    match fx
        .service
        .resolve(request(&fx, Some(agent)))
        .await
        .expect("second")
    {
        SecretOutcome::NotGranted { .. } => {}
        SecretOutcome::Ready(_) => panic!("expected NotGranted"),
    }
}

#[tokio::test]
async fn deny_and_filters_show_on_the_audit_log() {
    let fx = fixture().await;
    let agent = save_named_agent(&fx.deps, fx.project, "core-bot", AgentKind::Worker).await;
    let secret = plant(&fx).await;
    fx.service
        .record_denied(fx.project, secret.id(), Some(agent))
        .await
        .expect("deny");
    let denied = fx
        .service
        .list_uses_filtered(
            ProjectScope::Project(fx.project),
            10,
            Some(secret.id()),
            Some(agent),
        )
        .await
        .expect("filtered");
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0].outcome(), SecretUseOutcome::Denied);
    let other = fx
        .service
        .list_uses_filtered(
            ProjectScope::Project(fx.project),
            10,
            None,
            Some(kas_domain::AgentId::from_uuid(uuid::Uuid::from_u128(9))),
        )
        .await
        .expect("other agent");
    assert!(other.is_empty(), "{other:?}");
}
