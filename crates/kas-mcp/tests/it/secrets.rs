//! Coordinator and worker `list_secrets` and `propose_secret`: no value in any output.

use super::common::{fixture::fixture, http};
use kas_app::NewSecret;
use kas_domain::{SecretEnv, SecretName, SecretScope, SecretValue};

const SEEDED: &str = "fake-mcp-secret-value";

#[tokio::test]
#[allow(clippy::expect_used)]
async fn list_secrets_formats_names_for_coord_and_worker() {
    let fx = fixture("kas-mcp-secrets-wt").await;
    let secrets = fx.app.secrets().expect("secrets");
    secrets
        .create(
            fx.project_id,
            NewSecret {
                name: SecretName::new("API_TOKEN").expect("name"),
                description: "token".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
                roles: None,
            },
            SecretValue::new(SEEDED).expect("value"),
        )
        .await
        .expect("create");
    let expected = "API_TOKEN [default] project — token";
    let coord = http::call_coord_tool(&fx, "list_secrets", "{}").await;
    let worker = http::call_worker_tool(&fx, "list_secrets", "{}").await;
    assert_eq!(coord, expected);
    assert_eq!(worker, expected);
    assert!(!coord.contains(SEEDED), "{coord}");
    assert!(!worker.contains(SEEDED), "{worker}");
}

const PROPOSED: &str = "EXAMPLE_KEY_placeholder_mcp";

#[tokio::test]
#[allow(clippy::expect_used)]
async fn propose_secret_waits_for_the_user_and_never_echoes_the_value() {
    let fx = fixture("kas-mcp-secrets-propose").await;
    let args = format!(
        r#"{{"name":"LOCAL_DB_URL","value":"{PROPOSED}","description":"local db","env":"dev"}}"#
    );
    let worker = http::call_worker_tool(&fx, "propose_secret", &args).await;
    let coord = http::call_coord_tool(&fx, "propose_secret", &args).await;
    for text in [&worker, &coord] {
        assert!(text.contains("waiting for the user's approval"), "{text}");
        assert!(!text.contains(PROPOSED), "{text}");
    }
    let changesets = fx.app.changesets().expect("changesets");
    let sheets = changesets
        .list(fx.project_id, true, 10)
        .await
        .expect("list");
    assert_eq!(sheets.len(), 2);
    let json = serde_json::to_string(&sheets).expect("json");
    assert!(!json.contains(PROPOSED));
    let listed = fx
        .app
        .secrets()
        .expect("secrets")
        .list(fx.project_id, None, None)
        .await
        .expect("secrets");
    assert_eq!(listed.len(), 0);
}
