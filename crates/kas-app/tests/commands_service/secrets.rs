//! Injecting resolved secrets into a fake command run.

use super::support::{await_status, fixture, quick_script};
use kas_app::ports::{EnvFiles, SecretStore};
use kas_app::testing::{FakeEnvFiles, FakeSecretRepo, InMemorySecretStore};
use kas_app::{
    AppError, NewSecret, ProjectScope, RunCommandRequest, SecretOutcome, SecretRedaction,
    SecretRequest, SecretsService,
};
use kas_domain::{
    CommandClass, CommandStatus, RoleFilter, SecretEnv, SecretName, SecretScope, SecretValue,
    WaitMode,
};
use std::sync::Arc;

const VALUE: &str = "s3cr3t-value-for-tests";

fn planted_token() -> NewSecret {
    NewSecret {
        name: SecretName::new("API_TOKEN").expect("token name"),
        description: "command fixture".into(),
        scope: SecretScope::Project,
        env: SecretEnv::new("default").expect("env"),
        roles: Some(RoleFilter::All),
    }
}

async fn plant(secrets: &SecretsService, project: kas_domain::ProjectId) {
    secrets
        .create(
            project,
            planted_token(),
            SecretValue::new(VALUE).expect("value"),
        )
        .await
        .expect("create");
}

fn assert_masked(output: &[String]) {
    let text = output.join("\n");
    assert!(text.contains("‹secret:API_TOKEN›"), "{output:?}");
    assert!(!text.contains(VALUE), "{output:?}");
}

async fn resolved(fx: &super::support::Fixture) -> kas_app::ResolvedSecrets {
    let store = Arc::new(InMemorySecretStore::new());
    let secrets = SecretsService::new(
        fx.deps.clone(),
        Arc::new(FakeSecretRepo::new()),
        Arc::new(FakeEnvFiles::new()) as Arc<dyn EnvFiles>,
        Arc::clone(&store) as Arc<dyn SecretStore>,
    );
    plant(&secrets, fx.project_id).await;
    let outcome = secrets
        .resolve(SecretRequest {
            project: fx.project_id,
            agent: None,
            names: vec![SecretName::new("API_TOKEN").expect("name")],
            env: None,
            repo: None,
            command: Some("echo".into()),
        })
        .await
        .expect("resolve");
    assert!(matches!(outcome, SecretOutcome::Ready(_)), "{outcome:?}");
    match outcome {
        SecretOutcome::Ready(ready) => ready,
        SecretOutcome::NotGranted { .. } => kas_app::ResolvedSecrets::empty(),
    }
}

fn secret_req(
    fx: &super::support::Fixture,
    secrets: kas_app::ResolvedSecrets,
    env: Vec<(String, String)>,
) -> RunCommandRequest {
    RunCommandRequest {
        project: fx.project_id,
        agent: None,
        argv: vec!["echo".into(), "hi".into()],
        cwd: None,
        class: Some(CommandClass::Other),
        wait: WaitMode::Detached,
        env,
        secrets,
    }
}

fn child_env_value(env: &[(String, String)], key: &str) -> Option<String> {
    env.iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.clone())
}

#[tokio::test]
async fn child_sees_secret_and_output_is_masked() {
    let fx = fixture().await;
    let secrets = resolved(&fx).await;
    let debug_req = format!("{:?}", secret_req(&fx, secrets.clone(), Vec::new()));
    assert!(!debug_req.contains(VALUE), "{debug_req}");
    let debug_secrets = format!("{secrets:?}");
    assert!(!debug_secrets.contains(VALUE), "{debug_secrets}");
    fx.runner.push_script(quick_script(vec![VALUE, "plain"], 0));
    let run = fx
        .service
        .run(secret_req(&fx, secrets, Vec::new()))
        .await
        .expect("run");
    let finished = await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    let spawned = fx.runner.spawn_envs();
    let child = spawned.last().expect("spawn");
    assert_eq!(
        child_env_value(child, "API_TOKEN").as_deref(),
        Some(VALUE),
        "{child:?}"
    );
    let output = fx
        .service
        .output(ProjectScope::Owner, run.id(), 20)
        .expect("output");
    assert_masked(&output);
    let debug_run = format!("{finished:?}");
    let json_run = serde_json::to_string(&finished).expect("json");
    assert!(!debug_run.contains(VALUE), "{debug_run}");
    assert!(!json_run.contains(VALUE), "{json_run}");
}

#[tokio::test]
async fn project_secret_is_masked_without_injection() {
    let fx = fixture().await;
    let store = Arc::new(InMemorySecretStore::new());
    let repo = Arc::new(FakeSecretRepo::new());
    let secrets = SecretsService::new(
        fx.deps.clone(),
        Arc::clone(&repo) as Arc<dyn kas_app::SecretRepo>,
        Arc::new(FakeEnvFiles::new()) as Arc<dyn EnvFiles>,
        Arc::clone(&store) as Arc<dyn SecretStore>,
    );
    plant(&secrets, fx.project_id).await;
    fx.service.bind_redaction(SecretRedaction::new(
        repo as Arc<dyn kas_app::SecretRepo>,
        Arc::clone(&store) as Arc<dyn SecretStore>,
        Arc::clone(&fx.deps.agents),
    ));
    fx.runner.push_script(quick_script(vec![VALUE, "plain"], 0));
    let run = fx
        .service
        .run(secret_req(
            &fx,
            kas_app::ResolvedSecrets::empty(),
            Vec::new(),
        ))
        .await
        .expect("run");
    await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    let output = fx
        .service
        .output(ProjectScope::Owner, run.id(), 20)
        .expect("output");
    assert_masked(&output);
}

#[tokio::test]
async fn secret_name_clashing_with_env_is_validation() {
    let fx = fixture().await;
    let secrets = resolved(&fx).await;
    let err = fx
        .service
        .run(secret_req(
            &fx,
            secrets,
            vec![("API_TOKEN".into(), "already".into())],
        ))
        .await
        .expect_err("clash");
    assert!(
        matches!(err, AppError::Validation(ref message) if message.contains("clashes")),
        "{err}"
    );
}
