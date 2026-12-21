use super::*;
use kas_app::LaunchSpec;
use kas_app::NewSecret;
use kas_app::testing::{FakeEnvFiles, secrets_service};
use kas_domain::{SecretEnv, SecretName, SecretScope, SecretValue};

const VALUE: &str = "fake-spawn-secret-value";

fn launch_for(fx: &Fixture, agent: &Agent) -> LaunchSpec {
    fx.connector
        .launches()
        .into_iter()
        .find(|item| item.agent_id == agent.id())
        .expect("launch")
}

#[tokio::test]
async fn spawn_spec_has_exec_env_and_no_secret_value() {
    let mut fx = fixture();
    fx.deps.kas_bin = Some(std::path::PathBuf::from("/opt/kas"));
    let (_git, project) = create_project(&fx).await.unwrap();
    let files = std::sync::Arc::new(FakeEnvFiles::new());
    secrets_service(&fx.deps, &files)
        .create(
            project.id(),
            NewSecret {
                name: SecretName::new("SPAWN_TOKEN").unwrap(),
                description: "spawn".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("default").unwrap(),
                roles: None,
            },
            SecretValue::new(VALUE).unwrap(),
        )
        .await
        .unwrap();
    let (_service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let spec = launch_for(&fx, &agent);
    assert_eq!(
        spec.extra_env.get("KAS_MCP_URL"),
        Some("http://127.0.0.1:0")
    );
    assert_eq!(
        spec.extra_env.get("KAS_AGENT_TOKEN"),
        Some(format!("fake-mcp-token-{}", agent.id()).as_str())
    );
    assert_eq!(spec.extra_env.get("KAS_BIN"), Some("/opt/kas"));
    for (_, value) in spec.extra_env.iter() {
        assert_ne!(value, VALUE);
    }
}

#[tokio::test]
async fn spawn_omits_kas_bin_when_unset() {
    let fx = fixture();
    let (_git, _service, agent) = spawn_manual_worker(&fx).await;
    let spec = launch_for(&fx, &agent);
    assert!(spec.extra_env.get("KAS_BIN").is_none());
    assert!(spec.extra_env.get("KAS_MCP_URL").is_some());
}
