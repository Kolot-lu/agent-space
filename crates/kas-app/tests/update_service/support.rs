//! Shared fixture: a service over fake ports and a real `AgentService` on in-memory repos.

use kas_app::testing::{
    FakeBackupStore, FakeConnector, FakeInstaller, FakeReleaseFeed, FakeSettingsRepo,
    FakeStateFile, FakeUpdateSettings, FakeWorkspace, FixedClock, RecordingEventBus, UpdateLog,
    memory_deps, monogram_new_project, spawn_sample_worker, write_bare_git_dir,
};
use kas_app::{
    AgentService, DataService, ProjectScope, ProjectService, UpdatePhase, UpdatePorts,
    UpdateService, UpdateStatus,
};
use kas_domain::{Agent, AgentCommand, Project};
use std::cmp::Ordering;
use std::sync::Arc;
use std::time::Duration;
use time::OffsetDateTime;

pub(crate) const CURRENT: &str = "1.1.0";
pub(crate) const NEXT: &str = "1.2.0";

pub(crate) struct Fx {
    pub(crate) feed: Arc<FakeReleaseFeed>,
    pub(crate) installer: Arc<FakeInstaller>,
    pub(crate) state: Arc<FakeStateFile>,
    pub(crate) settings: Arc<FakeUpdateSettings>,
    pub(crate) backups: Arc<FakeBackupStore>,
    pub(crate) log: UpdateLog,
    pub(crate) clock: Arc<FixedClock>,
    pub(crate) agents: Arc<AgentService>,
    pub(crate) connector: Arc<FakeConnector>,
    pub(crate) service: Arc<UpdateService>,
    pub(crate) project: Project,
    repo: Arc<dyn kas_app::AgentRepo>,
    _git: tempfile::TempDir,
}

fn compare(left: &str, right: &str) -> Ordering {
    let parse = |v: &str| -> Vec<u64> { v.split('.').filter_map(|p| p.parse().ok()).collect() };
    parse(left).cmp(&parse(right))
}

pub(crate) async fn fixture() -> Fx {
    let log: UpdateLog = Arc::default();
    let feed = Arc::new(FakeReleaseFeed::new());
    let installer = Arc::new(FakeInstaller::new(Arc::clone(&log)));
    let state = Arc::new(FakeStateFile::new(Arc::clone(&log)));
    let settings = Arc::new(FakeUpdateSettings::new());
    let backups = Arc::new(FakeBackupStore::new("/data"));
    let clock = Arc::new(FixedClock::new(
        OffsetDateTime::UNIX_EPOCH + time::Duration::days(100),
    ));
    let connector = Arc::new(FakeConnector::new());
    let workspace = Arc::new(FakeWorkspace::new(
        std::env::temp_dir().join("kas-update-wt"),
    ));
    let deps = memory_deps(
        Arc::new(RecordingEventBus::new()),
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        workspace,
    );
    let repo = Arc::clone(&deps.agents);
    let (agents, _mailbox) = kas_app::build_agent_graph(deps.clone());
    let data = DataService::new(
        Arc::clone(&backups) as Arc<dyn kas_app::BackupStore>,
        Arc::new(FakeSettingsRepo::new()),
        Arc::clone(&deps.projects),
        Arc::clone(&deps.agents),
        39,
    );
    let git = tempfile::tempdir().unwrap();
    write_bare_git_dir(git.path(), "main");
    let project = ProjectService::new(deps)
        .create(monogram_new_project("Demo", git.path().to_path_buf()))
        .await
        .unwrap();
    let ports = UpdatePorts {
        feed: Arc::clone(&feed) as Arc<dyn kas_app::ReleaseFeed>,
        installer: Arc::clone(&installer) as Arc<dyn kas_app::UpdateInstaller>,
        state: Arc::clone(&state) as Arc<dyn kas_app::UpdateStateFile>,
        settings: Arc::clone(&settings) as Arc<dyn kas_app::UpdateSettingsStore>,
        clock: Arc::clone(&clock) as Arc<dyn kas_app::Clock>,
    };
    let service = UpdateService::new(ports, Arc::clone(&agents), data, CURRENT, compare);
    service.start().await.unwrap();
    Fx {
        feed,
        installer,
        state,
        settings,
        backups,
        log,
        clock,
        agents,
        connector,
        service,
        project,
        repo,
        _git: git,
    }
}

impl Fx {
    /// Offers `NEXT` and checks, ending in `Ready`.
    pub(crate) async fn ready(&self) -> UpdateStatus {
        let status = self.check_offering(NEXT).await;
        assert_eq!(status.phase, UpdatePhase::Ready);
        status
    }

    pub(crate) fn advance(&self, secs: u64) {
        self.clock.advance(Duration::from_secs(secs));
    }

    pub(crate) fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    /// Spawns an agent and starts a turn, so it is busy.
    pub(crate) async fn busy_agent(&self, name: &str) -> Agent {
        let agent = spawn_sample_worker(&self.agents, self.project.id(), name).await;
        self.agents
            .send_input(ProjectScope::Owner, agent.id(), "go".into())
            .await
            .unwrap();
        agent
    }

    /// A busy agent, a ready update and a started (still draining) apply.
    pub(crate) async fn draining_with(&self, name: &str) -> Agent {
        let agent = self.busy_agent(name).await;
        self.ready().await;
        self.service.apply(NEXT, false).await.unwrap();
        agent
    }

    pub(crate) fn phase(&self) -> UpdatePhase {
        self.service.status().phase
    }

    /// Moves the clock by `secs`, ticks, and returns the phase.
    pub(crate) async fn tick_after(&self, secs: u64) -> UpdatePhase {
        self.advance(secs);
        self.service.tick().await;
        self.phase()
    }

    pub(crate) fn assert_applied_calls(&self) {
        assert_eq!(self.calls(), ["state:Applying", "swap:1.2.0", "restart"]);
    }

    /// An aborted apply: back to `Ready`, no record, no drain.
    pub(crate) fn assert_apply_undone(&self) {
        assert_eq!(self.phase(), UpdatePhase::Ready);
        assert!(self.state.current().is_none());
        assert!(!self.agents.is_draining());
    }

    /// Offers `version` and runs a check.
    pub(crate) async fn check_offering(&self, version: &str) -> UpdateStatus {
        self.feed.offer(Some(version));
        self.service.check().await.unwrap()
    }

    pub(crate) async fn finish_turn(&self, agent: &Agent) {
        let mut row = self
            .agents
            .get(ProjectScope::Owner, agent.id())
            .await
            .unwrap();
        row.apply(AgentCommand::TurnFinished).unwrap();
        self.repo.save(&row).await.unwrap();
    }
}
