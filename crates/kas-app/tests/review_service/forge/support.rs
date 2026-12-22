//! Shared fixture: a connected project with one mapped repo, a fake forge and a fake workspace.

use super::super::{Fixture, Project, RepoId, Uuid, fixture};
use async_trait::async_trait;
use kas_app::testing::{
    FakeEnvFiles, FakeForge, FakeForgeLinkRepo, FakeForgeLinkRepo as Links, secrets_service,
};
use kas_app::{Delay, ForgeClients, ForgeService, NewSecret, SecretsService};
use kas_domain::{
    ForgeConnection, ForgeKind, ForgeOptions, ForgeSettings, Repo, RepoName, SecretEnv, SecretName,
    SecretScope, SecretValue,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

/// Token value that must never show up in stored or published output.
pub(super) const TOKEN: &str = "seed-token-value";
pub(super) const REMOTE: &str = "https://github.com/acme/app.git";

pub(super) struct ForgeFx {
    pub(super) fx: Fixture,
    pub(super) svc: Arc<ForgeService>,
    pub(super) forge: Arc<FakeForge>,
    pub(super) links: Arc<FakeForgeLinkRepo>,
    pub(super) secrets: Arc<SecretsService>,
}

/// Delay that records requested waits and parks after `limit` of them.
pub(super) struct TestDelay {
    waits: Mutex<Vec<Duration>>,
    limit: usize,
}

impl TestDelay {
    pub(super) fn new(limit: usize) -> Arc<Self> {
        Arc::new(Self {
            waits: Mutex::new(Vec::new()),
            limit,
        })
    }

    pub(super) fn waits(&self) -> Vec<u64> {
        self.waits
            .lock()
            .expect("waits")
            .iter()
            .map(Duration::as_secs)
            .collect()
    }
}

#[async_trait]
impl Delay for TestDelay {
    async fn wait(&self, duration: Duration) {
        let park = {
            let mut waits = self.waits.lock().expect("waits");
            waits.push(duration);
            waits.len() >= self.limit
        };
        if park {
            std::future::pending::<()>().await;
        }
    }
}

pub(super) async fn forge_fx() -> ForgeFx {
    forge_on(fixture().await, ForgeOptions::default(), Some("kas"), true).await
}

/// Connects the fixture's project to the fake forge. `mapped` gives the repo a github remote.
pub(super) async fn forge_on(
    fx: Fixture,
    options: ForgeOptions,
    label: Option<&str>,
    mapped: bool,
) -> ForgeFx {
    let files = Arc::new(FakeEnvFiles::new());
    let secrets: Arc<SecretsService> = Arc::new(secrets_service(&fx.deps, &files));
    let secret = secrets
        .create(
            fx.project,
            NewSecret {
                name: SecretName::new("FORGE_TOKEN").expect("name"),
                description: "forge token".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
                roles: None,
            },
            SecretValue::new(TOKEN).expect("value"),
        )
        .await
        .expect("secret");
    let conn = ForgeConnection::new(
        ForgeKind::GitHub,
        Url::parse("https://api.github.com").expect("url"),
        secret.id(),
    )
    .expect("connection");
    let settings =
        ForgeSettings::from_parts(Some(conn), Vec::new(), label, options).expect("settings");
    set_project(&fx, settings, mapped).await;
    let forge = Arc::new(FakeForge::new());
    forge.seed_suite();
    let links = Arc::new(Links::new());
    let svc = ForgeService::new(
        fx.deps.clone(),
        Arc::clone(&links) as Arc<dyn kas_app::ForgeLinkRepo>,
        Arc::clone(&secrets),
        ForgeClients::single(Arc::clone(&forge) as Arc<dyn kas_app::ForgeClient>),
        TestDelay::new(usize::MAX) as Arc<dyn Delay>,
    );
    svc.bind_review(Arc::clone(&fx.review));
    fx.review.bind_forge(Arc::clone(&svc));
    ForgeFx {
        fx,
        svc,
        forge,
        links,
        secrets,
    }
}

/// A second service over the same fakes that waits through `delay`.
pub(super) fn with_delay(fx: &ForgeFx, delay: Arc<TestDelay>) -> Arc<ForgeService> {
    let svc = ForgeService::new(
        fx.fx.deps.clone(),
        Arc::clone(&fx.links) as Arc<dyn kas_app::ForgeLinkRepo>,
        Arc::clone(&fx.secrets),
        ForgeClients::single(Arc::clone(&fx.forge) as Arc<dyn kas_app::ForgeClient>),
        delay as Arc<dyn Delay>,
    );
    svc.bind_review(Arc::clone(&fx.fx.review));
    svc
}

async fn set_project(fx: &Fixture, settings: ForgeSettings, mapped: bool) {
    let mut project: Project = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("load")
        .expect("project");
    if mapped {
        let old = project.repos()[0].clone();
        let repo = Repo::new(
            old.id(),
            fx.project,
            RepoName::new("app").expect("name"),
            old.path().to_path_buf(),
            "main".into(),
            Some(REMOTE.into()),
            Vec::new(),
        )
        .expect("repo");
        project.set_repos(vec![repo]).expect("repos");
    }
    project.set_forge(settings);
    fx.deps.projects.save(&project).await.expect("save");
}

pub(super) fn app_repo() -> RepoId {
    RepoId::from_uuid(Uuid::from_u128(2))
}

pub(super) use super::helpers::*;
