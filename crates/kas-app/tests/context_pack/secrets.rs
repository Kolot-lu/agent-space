use super::support::{built_pack, pack_fx};
use kas_app::NewSecret;
use kas_app::testing::{FakeEnvFiles, secrets_service};
use kas_domain::{RoleFilter, RoleName, SecretEnv, SecretName, SecretScope, SecretValue};
use std::sync::Arc;

const HINT: &str = "Secrets: never read .env files.";

async fn plant(fx: &super::support::PackFx, roles: Option<RoleFilter>) {
    let files = Arc::new(FakeEnvFiles::new());
    let secrets = Arc::new(secrets_service(&fx.deps, &files));
    secrets
        .create(
            fx.project,
            NewSecret {
                name: SecretName::new("PACK_TOKEN").expect("name"),
                description: "pack".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
                roles,
            },
            SecretValue::new("fake-pack-secret").expect("value"),
        )
        .await
        .expect("create");
    fx.context.bind_secrets(secrets);
}

#[tokio::test]
async fn pack_includes_secrets_line_when_role_may_use() {
    let fx = pack_fx().await;
    plant(&fx, None).await;
    let text = built_pack(&fx, "needs secret").await.render();
    assert!(text.contains(HINT), "{text}");
    assert!(text.contains("See list_secrets."), "{text}");
    assert!(!text.contains("fake-pack-secret"), "{text}");
}

#[tokio::test]
async fn pack_omits_secrets_line_without_usable_secret() {
    let fx = pack_fx().await;
    let empty = built_pack(&fx, "no secret").await.render();
    assert!(!empty.contains(HINT), "{empty}");

    plant(
        &fx,
        Some(RoleFilter::Roles(vec![
            RoleName::new("lead").expect("lead"),
        ])),
    )
    .await;
    let other = built_pack(&fx, "other role").await.render();
    assert!(!other.contains(HINT), "{other}");
}
