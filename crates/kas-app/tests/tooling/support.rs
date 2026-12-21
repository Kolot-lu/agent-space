//! Fixture wiring for tooling service tests.

use kas_app::ProjectScope;
use kas_app::testing::{ServiceBundle, service_bundle, write_bare_git_dir};
use kas_domain::{
    ChangeAuthor, EnvBinding, EnvValue, McpServerInput, McpServerName, McpTransport, RoleFilter,
    RoleName,
};
use std::ops::Deref;

pub(crate) const LEAK: &str = "super-secret-mcp-token-value";

pub(crate) struct Fx {
    bundle: ServiceBundle,
    pub files: std::sync::Arc<kas_app::testing::FakeRepoFiles>,
    pub repo: std::sync::Arc<kas_app::testing::FakeToolingRepo>,
    pub project: kas_domain::ProjectId,
    pub other: kas_domain::ProjectId,
    root: std::path::PathBuf,
    _git: tempfile::TempDir,
    _other_git: tempfile::TempDir,
}

impl Deref for Fx {
    type Target = ServiceBundle;

    fn deref(&self) -> &Self::Target {
        &self.bundle
    }
}

pub(crate) async fn fixture() -> Fx {
    let git = git_dir();
    let other_git = git_dir();
    let bundle = service_bundle("ToolA", "ToolB", git.path(), other_git.path()).await;
    Fx {
        files: std::sync::Arc::clone(&bundle.repo_files),
        repo: std::sync::Arc::clone(&bundle.tooling_repo),
        project: bundle.project_id(),
        other: bundle.other_id(),
        root: git.path().to_path_buf(),
        bundle,
        _git: git,
        _other_git: other_git,
    }
}

fn git_dir() -> tempfile::TempDir {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    git
}

impl Fx {
    pub(crate) fn project_root(&self) -> &std::path::Path {
        &self.root
    }
}

pub(crate) fn owner() -> ProjectScope {
    ProjectScope::Owner
}

pub(crate) fn name(value: &str) -> McpServerName {
    McpServerName::new(value).expect("name")
}

pub(crate) fn stdio_input(server: &str, env: Vec<EnvBinding>) -> McpServerInput {
    stdio_roles(server, env, RoleFilter::All)
}

pub(crate) fn stdio_roles(server: &str, env: Vec<EnvBinding>, roles: RoleFilter) -> McpServerInput {
    McpServerInput::new(
        name(server),
        McpTransport::Stdio {
            command: "npx".into(),
            args: vec!["-y".into()],
            env,
        },
        roles,
    )
    .expect("input")
}

pub(crate) fn plain(key: &str, value: &str) -> EnvBinding {
    EnvBinding::env(
        key,
        EnvValue::Plain {
            value: value.into(),
        },
    )
    .expect("env")
}

pub(crate) fn role(value: &str) -> RoleName {
    RoleName::new(value).expect("role")
}

pub(crate) fn agent_author(fx: &Fx) -> ChangeAuthor {
    ChangeAuthor::Agent { agent: fx.agent }
}

pub(crate) async fn add_github(fx: &Fx) {
    fx.tooling
        .add_server(
            owner(),
            fx.project,
            stdio_input("github", vec![plain("DEBUG", "1")]),
            kas_domain::ToolSource::User,
        )
        .await
        .expect("add");
}

pub(crate) fn tooling_events(fx: &Fx) -> usize {
    fx.bus
        .published()
        .into_iter()
        .filter(|event| matches!(event, kas_app::AppEvent::ToolingChanged { .. }))
        .count()
}
