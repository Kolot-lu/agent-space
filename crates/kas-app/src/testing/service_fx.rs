//! Shared in-memory graph for changeset and tooling service tests.

#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use super::settings_fx::{
    allowed_connector, autonomy_with_notes, deps_with_connector, load_settings, memory_and_rules,
    secrets_service_with_vault, tooling_service_at, two_named_projects,
};
use super::{
    FakeChangesetRepo, FakeRepoFiles, FakeToolingRepo, InMemoryFeedRepo, InMemorySecretStore,
    RecordingEventBus, save_named_agent,
};
use crate::ports::{ChangesetRepo, FeedRepo};
use crate::{
    AutonomyService, ChangesetService, ChangesetTargets, Deps, RulesService, SecretsService,
    SettingsService, ToolingService, build_agent_graph,
};
use kas_domain::{AgentId, AgentKind, Project, ProjectId, RepoId};
use std::path::Path;
use std::sync::Arc;

/// In-memory services wired the way changeset and tooling tests need them.
pub struct ServiceBundle {
    /// Recording event bus.
    pub bus: Arc<RecordingEventBus>,
    /// In-memory feed.
    pub feed: Arc<InMemoryFeedRepo>,
    /// Scripted repository files.
    pub repo_files: Arc<FakeRepoFiles>,
    /// In-memory changesets behind [`Self::changesets`].
    pub changeset_repo: Arc<FakeChangesetRepo>,
    /// In-memory MCP server rows.
    pub tooling_repo: Arc<FakeToolingRepo>,
    /// Loaded settings cache.
    pub settings: Arc<SettingsService>,
    /// Rules service.
    pub rules: Arc<RulesService>,
    /// Autonomy service.
    pub autonomy: Arc<AutonomyService>,
    /// Secrets service.
    pub secrets: SecretsService,
    /// In-memory vault behind [`Self::secrets`].
    pub vault: Arc<InMemorySecretStore>,
    /// Tooling service.
    pub tooling: Arc<ToolingService>,
    /// Changeset service.
    pub changesets: Arc<ChangesetService>,
    /// Shared deps.
    pub deps: Deps,
    /// First project.
    pub project: Project,
    /// Second project.
    pub other: Project,
    /// Coordinator of the first project.
    pub agent: AgentId,
}

impl ServiceBundle {
    /// First project id.
    #[must_use]
    pub fn project_id(&self) -> ProjectId {
        self.project.id()
    }

    /// Second project id.
    #[must_use]
    pub fn other_id(&self) -> ProjectId {
        self.other.id()
    }

    /// First repository of the first project.
    #[must_use]
    pub fn first_repo(&self) -> (RepoId, std::path::PathBuf) {
        let repo = self.project.repos().first().expect("repo");
        (repo.id(), repo.path().to_path_buf())
    }
}

/// Builds two projects at `root` and `other_root` with changeset targets attached.
pub async fn service_bundle(
    first: &str,
    second: &str,
    root: &Path,
    other_root: &Path,
) -> ServiceBundle {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = allowed_connector();
    let deps = deps_with_connector(&bus, &connector);
    let (project, other) = two_named_projects(&deps, first, second, root, other_root).await;
    let agent = save_named_agent(&deps, project.id(), "lead", AgentKind::Coordinator).await;
    let feed = Arc::new(InMemoryFeedRepo::new());
    let repo_files = Arc::new(FakeRepoFiles::new());
    let tooling_repo = Arc::new(FakeToolingRepo::new());
    let settings = load_settings(&connector, &bus).await;
    let (memory, rules, _) = memory_and_rules(&deps);
    let (secrets, vault) = secrets_service_with_vault(&deps);
    let tooling = Arc::new(tooling_service_at(
        &deps,
        secrets.clone(),
        &repo_files,
        &tooling_repo,
        root.join(".kas-data"),
    ));
    let autonomy = autonomy_with_notes(&deps, &feed);
    let (agents, _) = build_agent_graph(deps.clone());
    agents.bind_tooling(Arc::clone(&tooling));
    let stored = deps.clone();
    let changeset_repo = Arc::new(FakeChangesetRepo::new());
    let changesets = ChangesetService::new(
        deps,
        Arc::clone(&changeset_repo) as Arc<dyn ChangesetRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        ChangesetTargets {
            settings: Arc::clone(&settings),
            rules: Arc::clone(&rules),
            memory,
            secrets: Arc::new(secrets.clone()),
            autonomy: Arc::clone(&autonomy),
            agents,
            tooling: Arc::clone(&tooling),
            plan: crate::PlanSlot::default(),
        },
    );
    ServiceBundle {
        bus,
        feed,
        repo_files,
        changeset_repo,
        tooling_repo,
        settings,
        rules,
        autonomy,
        secrets,
        vault,
        tooling,
        changesets,
        deps: stored,
        project,
        other,
        agent,
    }
}
