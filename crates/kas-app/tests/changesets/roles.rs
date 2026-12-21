//! Applying `SetSecretRoles` and failing a stale `from`.

use super::support::{agent_author, fixture, propose};
use kas_app::{NewSecret, ProjectScope};
use kas_domain::{
    ChangeAuthor, ChangeKind, ItemStatus, RoleFilter, RoleName, SecretEnv, SecretId, SecretName,
    SecretScope, SecretValue,
};

const VALUE: &str = "s3cr3t-value-for-tests";

async fn plant_secret(fx: &super::support::Fx) -> kas_domain::Secret {
    fx.secrets
        .create(
            fx.project,
            NewSecret {
                name: SecretName::new("API_TOKEN").expect("token name"),
                description: "roles fixture".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
                roles: Some(RoleFilter::All),
            },
            SecretValue::new(VALUE).expect("value"),
        )
        .await
        .expect("secret")
}

fn core_only() -> RoleFilter {
    RoleFilter::Roles(vec![RoleName::new("core").expect("role")])
}

fn lead_only() -> RoleFilter {
    RoleFilter::Roles(vec![RoleName::new("lead").expect("role")])
}

fn roles_kind(secret: SecretId, roles: RoleFilter) -> ChangeKind {
    ChangeKind::SetSecretRoles {
        secret,
        name: SecretName::new("API_TOKEN").expect("name"),
        from: RoleFilter::All,
        roles,
    }
}

async fn stored_roles(fx: &super::support::Fx, id: SecretId) -> RoleFilter {
    fx.secrets
        .list(fx.project, None, None)
        .await
        .expect("list")
        .into_iter()
        .find(|item| item.id() == id)
        .expect("stored")
        .roles()
        .clone()
}

async fn propose_grant(
    fx: &super::support::Fx,
    author: ChangeAuthor,
    secret: SecretId,
) -> kas_domain::Changeset {
    propose(
        fx,
        author,
        "grant core",
        vec![roles_kind(secret, core_only())],
    )
    .await
}

#[tokio::test]
async fn user_apply_updates_secret_roles() {
    let fx = fixture().await;
    let secret = plant_secret(&fx).await;
    let sheet = propose_grant(&fx, ChangeAuthor::User, secret.id()).await;
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Applied));
    assert_eq!(stored_roles(&fx, secret.id()).await, core_only());
}

#[tokio::test]
async fn stale_from_fails_the_item() {
    let fx = fixture().await;
    let secret = plant_secret(&fx).await;
    let sheet = propose_grant(&fx, agent_author(&fx), secret.id()).await;
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Pending));
    fx.secrets
        .set_roles(ProjectScope::Project(fx.project), secret.id(), lead_only())
        .await
        .expect("mutate");
    let decided = fx
        .service
        .approve(fx.project, sheet.id(), None)
        .await
        .expect("approve");
    match decided.items()[0].status() {
        ItemStatus::Failed { error } => {
            assert!(error.contains("from"), "{error}");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert_eq!(stored_roles(&fx, secret.id()).await, lead_only());
}
