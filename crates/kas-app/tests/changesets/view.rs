//! Read-only `settings_view` and `my_settings`.

use super::support::{feed_len, fixture, propose, role};
use kas_app::testing::sample_model;
use kas_app::{NewSecret, RuleInput, SettingsSection};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, ChangeAuthor, ChangeKind, PermissionMode, ProjectId,
    Repo, RepoId, RepoName, RoleName, RuleScope, RuleSource, SecretEnv, SecretName, SecretScope,
    SecretValue, Sender,
};

const LEAK: &str = "super-secret-value-must-not-leak";

fn named(title: &str, scope: RuleScope) -> RuleInput {
    RuleInput {
        title: title.into(),
        body: "body".into(),
        scope,
        tags: Vec::new(),
        reason: None,
    }
}

fn other_role() -> RoleName {
    RoleName::new("docs").expect("role")
}

async fn snapshot(fx: &super::support::Fx) -> (usize, usize) {
    (feed_len(fx).await, fx.bus.published().len())
}

async fn add_active(fx: &super::support::Fx, title: &str, scope: RuleScope) {
    fx.rules
        .add_by_user(fx.project, named(title, scope))
        .await
        .expect("active");
}

async fn add_then_retire(fx: &super::support::Fx, title: &str) {
    let view = fx
        .rules
        .add_by_user(fx.project, named(title, RuleScope::Project))
        .await
        .expect("rule");
    fx.rules
        .retire(fx.project, view.record.id(), None)
        .await
        .expect("retire");
}

async fn put_secret(fx: &super::support::Fx, name: &str, scope: SecretScope, value: &str) {
    fx.secrets
        .create(
            fx.project,
            NewSecret {
                name: SecretName::new(name).expect("name"),
                description: "fixture secret".into(),
                scope,
                env: SecretEnv::default_env(),
                roles: None,
            },
            SecretValue::new(value).expect("value"),
        )
        .await
        .expect("secret");
}

#[tokio::test]
async fn all_fills_every_section_and_one_section_leaves_the_rest_empty() {
    let fx = fixture().await;
    let all = fx
        .service
        .settings_view(fx.project, SettingsSection::All)
        .await
        .expect("all");
    assert!(all.roles.is_some());
    assert!(all.autonomy.is_some());
    assert!(all.rules.is_some());
    assert!(all.secrets.is_some());
    assert!(all.repos.is_some());
    assert!(all.open_changesets.is_some());
    let roles = fx
        .service
        .settings_view(fx.project, SettingsSection::Roles)
        .await
        .expect("roles");
    assert!(roles.roles.is_some());
    assert!(roles.autonomy.is_none());
    assert!(roles.rules.is_none());
    assert!(roles.secrets.is_none());
    assert!(roles.repos.is_none());
    assert!(roles.open_changesets.is_none());
}

#[tokio::test]
async fn role_override_and_default_models_are_marked() {
    let fx = fixture().await;
    fx.settings
        .set_role_override(fx.project, role(), Some(sample_model()))
        .await
        .expect("override");
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let agent = Agent::new(
        id,
        fx.project,
        AgentName::new("scribe").expect("name"),
        other_role(),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    fx.deps.agents.save(&agent).await.expect("agent");
    let view = fx
        .service
        .settings_view(fx.project, SettingsSection::Roles)
        .await
        .expect("roles");
    let roles = view.roles.expect("roles");
    let core = roles.iter().find(|row| row.role == role()).expect("core");
    let docs = roles
        .iter()
        .find(|row| row.role == other_role())
        .expect("docs");
    assert_eq!(core.source, kas_app::RoleModelSource::Override);
    assert_eq!(docs.source, kas_app::RoleModelSource::Default);
}

#[tokio::test]
async fn rule_counts_skip_retired() {
    let fx = fixture().await;
    add_active(&fx, "keep active", RuleScope::Project).await;
    add_then_retire(&fx, "old rule").await;
    fx.rules
        .propose(
            fx.project,
            Sender::Agent { id: fx.agent },
            RuleSource::Agent,
            named("waiting", RuleScope::Project),
        )
        .await
        .expect("proposed");
    let counts = fx
        .service
        .settings_view(fx.project, SettingsSection::Rules)
        .await
        .expect("rules")
        .rules
        .expect("counts");
    assert_eq!(counts.active, 1);
    assert_eq!(counts.proposed, 1);
}

#[tokio::test]
async fn secret_names_omit_values_even_in_debug() {
    let fx = fixture().await;
    put_secret(&fx, "API_KEY", SecretScope::Project, LEAK).await;
    let view = fx
        .service
        .settings_view(fx.project, SettingsSection::Secrets)
        .await
        .expect("secrets");
    let names = view.secrets.as_ref().expect("names");
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].name.as_str(), "API_KEY");
    let dumped = format!("{view:?}");
    assert!(!dumped.contains(LEAK), "{dumped}");
    let mine = fx.service.my_settings(fx.agent).await.expect("mine");
    let mine_dump = format!("{mine:?}");
    assert!(!mine_dump.contains(LEAK), "{mine_dump}");
}

#[tokio::test]
async fn my_settings_filters_rules_and_other_repo_secrets() {
    let fx = fixture().await;
    add_active(&fx, "core only", RuleScope::Role(role())).await;
    add_active(&fx, "docs only", RuleScope::Role(other_role())).await;
    add_then_retire(&fx, "retired core").await;
    add_active(&fx, "project wide", RuleScope::Project).await;
    let other = add_second_repo(&fx).await;
    put_secret(
        &fx,
        "OWN_KEY",
        SecretScope::Repo { repo: fx.repo },
        "own-secret",
    )
    .await;
    put_secret(
        &fx,
        "OTHER_KEY",
        SecretScope::Repo { repo: other },
        "other-secret",
    )
    .await;
    let mine = fx.service.my_settings(fx.agent).await.expect("mine");
    assert_eq!(mine.role, Some(role()));
    assert!(mine.rules.contains(&"core only".into()));
    assert!(mine.rules.contains(&"project wide".into()));
    assert!(!mine.rules.contains(&"docs only".into()));
    assert!(!mine.rules.contains(&"retired core".into()));
    let names: Vec<_> = mine
        .secrets
        .iter()
        .map(|secret| secret.name.as_str())
        .collect();
    assert!(names.contains(&"OWN_KEY"));
    assert!(!names.contains(&"OTHER_KEY"));
}

#[tokio::test]
async fn reads_leave_feed_and_bus_unchanged() {
    let fx = fixture().await;
    propose(
        &fx,
        ChangeAuthor::User,
        "open later",
        vec![ChangeKind::StartIndexing],
    )
    .await;
    let before = snapshot(&fx).await;
    fx.service
        .settings_view(fx.project, SettingsSection::All)
        .await
        .expect("view");
    fx.service.my_settings(fx.agent).await.expect("mine");
    assert_eq!(snapshot(&fx).await, before);
}

#[tokio::test]
async fn unknown_project_is_not_found() {
    let fx = fixture().await;
    let missing = ProjectId::from_uuid(fx.deps.ids.next_uuid());
    let err = fx
        .service
        .settings_view(missing, SettingsSection::All)
        .await
        .expect_err("missing");
    assert!(matches!(
        err,
        kas_app::AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}

async fn add_second_repo(fx: &super::support::Fx) -> RepoId {
    let mut project = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("load")
        .expect("project");
    let id = RepoId::from_uuid(fx.deps.ids.next_uuid());
    let repo = Repo::new(
        id,
        fx.project,
        RepoName::new("other").expect("repo"),
        fx.repo_path.join("other"),
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    let mut repos = project.repos().to_vec();
    repos.push(repo);
    project.set_repos(repos).expect("repos");
    fx.deps.projects.save(&project).await.expect("save");
    id
}
