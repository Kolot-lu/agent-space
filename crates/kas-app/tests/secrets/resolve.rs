//! Grants, lookup, audit and UI skip for [`kas_app::SecretsService::resolve`].

use super::support::{fixture, name, new_secret, secret_value};
use kas_app::ports::SecretStore;
use kas_app::testing::save_named_agent;
use kas_app::{AppError, AppEvent, ProjectScope, SecretOutcome, SecretRequest};
use kas_domain::{AgentKind, Repo, RepoId, RepoName, RoleFilter, RoleName, SecretScope};

const VALUE: &str = "s3cr3t-value-for-tests";
const OTHER: &str = "s3cr3t-other-repo-value";

fn request(
    fx: &super::support::Fx,
    names: &[&str],
    agent: Option<kas_domain::AgentId>,
) -> SecretRequest {
    SecretRequest {
        project: fx.project,
        agent,
        names: names.iter().map(|item| name(item)).collect(),
        env: None,
        repo: None,
        command: Some("echo hi".into()),
    }
}

fn lead_only() -> RoleFilter {
    RoleFilter::Roles(vec![RoleName::new("lead").expect("role")])
}

async fn create_named(
    fx: &super::support::Fx,
    secret_name: &str,
    scope: SecretScope,
    value: &str,
    roles: Option<RoleFilter>,
) -> kas_domain::Secret {
    let mut new = new_secret(scope, "default", secret_name);
    new.roles = roles;
    fx.service
        .create(fx.project, new, secret_value(value))
        .await
        .expect("create")
}

async fn core_worker(fx: &super::support::Fx) -> kas_domain::AgentId {
    save_named_agent(&fx.deps, fx.project, "core-bot", AgentKind::Worker).await
}

async fn lead_token(fx: &super::support::Fx) -> kas_domain::Secret {
    create_named(
        fx,
        "API_TOKEN",
        SecretScope::Project,
        VALUE,
        Some(lead_only()),
    )
    .await
}

#[tokio::test]
async fn role_not_in_filter_is_not_granted_and_audits_nothing() {
    let fx = fixture().await;
    let agent = core_worker(&fx).await;
    let secret = lead_token(&fx).await;
    let outcome = fx
        .service
        .resolve(request(&fx, &["API_TOKEN"], Some(agent)))
        .await
        .expect("resolve");
    match outcome {
        SecretOutcome::NotGranted { role, secrets } => {
            assert_eq!(role.as_str(), "core");
            assert_eq!(secrets.len(), 1);
            assert_eq!(secrets[0].0, secret.id());
            assert_eq!(secrets[0].1.as_str(), "API_TOKEN");
        }
        SecretOutcome::Ready(_) => panic!("expected NotGranted"),
    }
    let uses = fx
        .service
        .list_uses(ProjectScope::Project(fx.project), 10)
        .await
        .expect("uses");
    assert!(uses.is_empty(), "{uses:?}");
    assert!(
        !fx.bus
            .published()
            .iter()
            .any(|event| matches!(event, AppEvent::SecretUsed { .. }))
    );
}

#[tokio::test]
async fn grant_then_retry_resolves() {
    let fx = fixture().await;
    let agent = core_worker(&fx).await;
    let secret = lead_token(&fx).await;
    let denied = fx
        .service
        .resolve(request(&fx, &["API_TOKEN"], Some(agent)))
        .await
        .expect("denied");
    assert!(matches!(denied, SecretOutcome::NotGranted { .. }));
    fx.service
        .set_roles(
            ProjectScope::Project(fx.project),
            secret.id(),
            RoleFilter::Roles(vec![
                RoleName::new("lead").expect("role"),
                RoleName::new("core").expect("role"),
            ]),
        )
        .await
        .expect("grant");
    let ready = fx
        .service
        .resolve(request(&fx, &["API_TOKEN"], Some(agent)))
        .await
        .expect("retry");
    match ready {
        SecretOutcome::Ready(resolved) => {
            let value = resolved.iter().next().expect("one").1;
            assert_eq!(value.expose(), VALUE);
            let debug = format!("{resolved:?}");
            assert!(!debug.contains(VALUE), "{debug}");
        }
        SecretOutcome::NotGranted { .. } => panic!("expected Ready"),
    }
}

#[tokio::test]
async fn agent_none_skips_the_grant_check() {
    let fx = fixture().await;
    lead_token(&fx).await;
    let ui = fx
        .service
        .resolve(request(&fx, &["API_TOKEN"], None))
        .await
        .expect("ui");
    assert!(matches!(ui, SecretOutcome::Ready(_)), "{ui:?}");
}

#[tokio::test]
async fn repo_scoped_secret_beats_project() {
    let fx = fixture().await;
    create_named(&fx, "API_TOKEN", SecretScope::Project, VALUE, None).await;
    create_named(
        &fx,
        "API_TOKEN",
        SecretScope::Repo { repo: fx.repo },
        OTHER,
        None,
    )
    .await;
    let mut req = request(&fx, &["API_TOKEN"], None);
    req.repo = Some(fx.repo);
    match fx.service.resolve(req).await.expect("resolve") {
        SecretOutcome::Ready(resolved) => {
            assert_eq!(resolved.iter().next().expect("one").1.expose(), OTHER);
        }
        SecretOutcome::NotGranted { .. } => panic!("expected Ready"),
    }
}

#[tokio::test]
async fn several_repo_matches_without_repo_are_validation() {
    let fx = fixture().await;
    let other_dir = tempfile::tempdir().expect("other");
    let mut project = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("get")
        .expect("project");
    let extra = Repo::new(
        RepoId::from_uuid(fx.deps.ids.next_uuid()),
        project.id(),
        RepoName::new("other").expect("repo"),
        other_dir.path().to_path_buf(),
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    let extra_id = extra.id();
    let mut repos = project.repos().to_vec();
    repos.push(extra);
    project.set_repos(repos).expect("set repos");
    fx.deps.projects.save(&project).await.expect("save");
    create_named(
        &fx,
        "API_TOKEN",
        SecretScope::Repo { repo: fx.repo },
        VALUE,
        None,
    )
    .await;
    create_named(
        &fx,
        "API_TOKEN",
        SecretScope::Repo { repo: extra_id },
        OTHER,
        None,
    )
    .await;
    let err = fx
        .service
        .resolve(request(&fx, &["API_TOKEN"], None))
        .await
        .expect_err("ambiguous");
    assert!(
        matches!(err, AppError::Validation(ref message) if message.contains("several repos")),
        "{err}"
    );
}

#[tokio::test]
async fn unknown_name_is_not_found() {
    let fx = fixture().await;
    let err = fx
        .service
        .resolve(request(&fx, &["MISSING"], None))
        .await
        .expect_err("missing");
    assert!(
        matches!(
            err,
            AppError::NotFound {
                entity: "secret",
                ..
            }
        ),
        "{err}"
    );
    assert!(err.to_string().contains("MISSING"), "{err}");
}

#[tokio::test]
async fn ready_writes_one_audit_row_and_event_without_the_value() {
    let fx = fixture().await;
    let secret = create_named(&fx, "API_TOKEN", SecretScope::Project, VALUE, None).await;
    match fx
        .service
        .resolve(request(&fx, &["API_TOKEN"], None))
        .await
        .expect("resolve")
    {
        SecretOutcome::Ready(_) => {}
        SecretOutcome::NotGranted { .. } => panic!("expected Ready"),
    }
    let uses = fx
        .service
        .list_uses(ProjectScope::Project(fx.project), 10)
        .await
        .expect("uses");
    assert_eq!(uses.len(), 1);
    assert_eq!(uses[0].secret(), secret.id());
    assert_eq!(uses[0].command(), Some("echo hi"));
    let debug = format!("{:?}", uses[0]);
    assert!(!debug.contains(VALUE), "{debug}");
    let events = format!("{:?}", fx.bus.published());
    assert!(
        fx.bus.published().iter().any(|event| matches!(
            event,
            AppEvent::SecretUsed {
                project,
                secret: used_id
            } if *project == fx.project && *used_id == secret.id()
        )),
        "{events}"
    );
    assert!(!events.contains(VALUE), "{events}");
}

#[tokio::test]
async fn missing_vault_value_is_not_found() {
    let fx = fixture().await;
    let secret = create_named(&fx, "API_TOKEN", SecretScope::Project, VALUE, None).await;
    fx.store.delete(&secret.key()).expect("drop value");
    let err = fx
        .service
        .resolve(request(&fx, &["API_TOKEN"], None))
        .await
        .expect_err("missing value");
    assert!(
        err.to_string().contains("value for secret API_TOKEN"),
        "{err}"
    );
}

#[tokio::test]
async fn list_uses_needs_a_project_scope() {
    let fx = fixture().await;
    let err = fx
        .service
        .list_uses(ProjectScope::Owner, 10)
        .await
        .expect_err("owner");
    assert!(matches!(err, AppError::Validation(_)), "{err}");
}
