//! Test-only process fakes that pin the kill/wait finish order.

use super::support::Fixture;
use kas_app::ports::{CommandRunner, RunningProcess};
use kas_app::testing::{FakeProgressParsers, manual_governor};
use kas_app::{
    AppResult, CommandDeps, CommandLimits, CommandService, MessageDeliverer, ProgressParsers,
    SystemMonitor,
};
use kas_domain::WaitMode;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;

pub(super) async fn race_fixture(process: Arc<RaceProcess>) -> (Fixture, Arc<CommandService>) {
    let fx = super::support::fixture().await;
    let runner = Arc::new(FixedRunner { process });
    let settings = Arc::clone(&fx.settings) as Arc<dyn kas_app::SettingsRepo>;
    let governor = manual_governor(Arc::clone(&settings), CommandLimits::default());
    let service = CommandService::new(
        CommandDeps {
            runner: runner as Arc<dyn CommandRunner>,
            monitor: Arc::clone(&fx.monitor) as Arc<dyn SystemMonitor>,
            parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>,
            clock: Arc::clone(&fx.clock) as Arc<dyn kas_app::Clock>,
            ids: Arc::clone(&fx.deps.ids),
            bus: Arc::clone(&fx.bus) as Arc<dyn kas_app::EventBus>,
            deliverer: Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
            agents: Arc::clone(&fx.deps.agents),
            projects: Arc::clone(&fx.deps.projects),
            settings,
            storage: None,
            run_logs: None,
            output_bytes: None,
            journal: None,
            history: None,
        },
        governor,
    );
    (fx, service)
}

pub(super) async fn run_heavy_on(
    service: &CommandService,
    fx: &Fixture,
    agent: kas_domain::AgentId,
) -> kas_domain::CommandRun {
    service
        .run(super::support::heavy_req(
            fx,
            Some(agent),
            WaitMode::Detached,
        ))
        .await
        .unwrap()
}

/// A detached dev server (class server), the way a coordinator starts one.
pub(super) async fn run_server_on(
    service: &CommandService,
    fx: &Fixture,
    agent: kas_domain::AgentId,
) -> kas_domain::CommandRun {
    let mut request = super::support::heavy_req(fx, Some(agent), WaitMode::Detached);
    request.argv = vec!["python3".into(), "-m".into(), "http.server".into()];
    request.class = Some(kas_domain::CommandClass::Server);
    service.run(request).await.unwrap()
}

struct FixedRunner {
    process: Arc<RaceProcess>,
}

#[async_trait::async_trait]
impl CommandRunner for FixedRunner {
    async fn spawn(
        &self,
        _argv: &[String],
        _cwd: &Path,
        _extra_env: &[(String, String)],
    ) -> AppResult<Box<dyn RunningProcess>> {
        Ok(Box::new(Arc::clone(&self.process)))
    }
}

/// Process whose `wait` either unblocks on `kill_tree` or stays pending until released.
pub(super) struct RaceProcess {
    hold_wait: bool,
    killed: AtomicBool,
    released: AtomicBool,
    kill_notify: Notify,
    wait_notify: Notify,
}

impl RaceProcess {
    pub(super) fn immediate_on_kill() -> Self {
        Self::new(false)
    }

    pub(super) fn hold_wait() -> Self {
        Self::new(true)
    }

    fn new(hold_wait: bool) -> Self {
        Self {
            hold_wait,
            killed: AtomicBool::new(false),
            released: AtomicBool::new(false),
            kill_notify: Notify::new(),
            wait_notify: Notify::new(),
        }
    }

    pub(super) fn release_wait(&self) {
        self.released.store(true, Ordering::SeqCst);
        self.wait_notify.notify_waiters();
    }

    async fn next_line(&self) -> Option<String> {
        wait_flag(&self.killed, &self.kill_notify).await;
        None
    }

    async fn wait(&self) -> AppResult<i32> {
        if self.hold_wait {
            wait_flag(&self.released, &self.wait_notify).await;
        } else {
            wait_flag(&self.killed, &self.kill_notify).await;
        }
        Ok(137)
    }

    async fn kill_tree(&self) -> AppResult<()> {
        self.killed.store(true, Ordering::SeqCst);
        self.kill_notify.notify_waiters();
        tokio::task::yield_now().await;
        Ok(())
    }
}

#[async_trait::async_trait]
impl RunningProcess for RaceProcess {
    fn pid(&self) -> Option<u32> {
        Some(9)
    }

    async fn next_line(&self) -> Option<String> {
        RaceProcess::next_line(self).await
    }

    async fn wait(&self) -> AppResult<i32> {
        RaceProcess::wait(self).await
    }

    async fn kill_tree(&self) -> AppResult<()> {
        RaceProcess::kill_tree(self).await
    }

    fn tree_rss_bytes(&self) -> Option<u64> {
        Some(256)
    }
}

async fn wait_flag(flag: &AtomicBool, notify: &Notify) {
    loop {
        let notified = notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if flag.load(Ordering::SeqCst) {
            return;
        }
        notified.await;
    }
}
