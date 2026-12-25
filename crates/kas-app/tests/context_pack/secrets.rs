use super::support::{built_pack, pack_fx, task_text};
use kas_app::NewSecret;
use kas_app::testing::secrets_service;
use kas_domain::{RoleFilter, RoleName, SecretEnv, SecretName, SecretScope, SecretValue};
use std::sync::Arc;

const HINT: &str = "Secrets for local work:";
const ENV_RULE: &str = "Never read, cat, grep or print .env* files";
const BUDGET: &str = "Context budget:";

async fn plant(fx: &super::support::PackFx, roles: Option<RoleFilter>) {
    let secrets = Arc::new(secrets_service(&fx.deps));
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
    assert!(text.contains(ENV_RULE), "{text}");
    assert!(text.contains("See list_secrets."), "{text}");
    assert!(!text.contains("fake-pack-secret"), "{text}");
}

#[tokio::test]
async fn pack_includes_budget_line_without_secrets() {
    let fx = pack_fx().await;
    let pack = built_pack(&fx, "no secret").await;
    let text = task_text(&pack);
    assert!(text.contains(BUDGET), "{text}");
    assert!(text.contains("run_command"), "{text}");
    assert!(text.contains("search_command_output"), "{text}");
    assert!(text.contains("read_command_output"), "{text}");
    assert!(text.contains("get_code_map"), "{text}");
    assert!(text.contains("search_memory"), "{text}");
    assert!(text.contains("line range"), "{text}");
    assert!(text.contains(ENV_RULE), "{text}");
    assert!(text.contains(".env.example"), "{text}");
    assert!(!text.contains(HINT), "{text}");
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
