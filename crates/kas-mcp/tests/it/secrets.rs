//! Coordinator and worker `list_secrets` text, and no seeded value in the output.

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
