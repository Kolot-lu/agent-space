//! Which provider CLIs may be started, and the log of every start.

use crate::setup::SearchRoots;
use kas_app::{AppResult, PipedProcess, ProcessSpawner, ProcessSpec};
use kas_domain::ProviderId;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The provider CLIs a daemon or doctor run may use.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ProviderClis {
    /// The CLIs installed on this machine.
    #[default]
    Installed,
    /// Only what lies in this directory, or a path saved in settings. Starting an installed
    /// CLI anyway ends the process, so a test cannot reach one unnoticed.
    Isolated(PathBuf),
}

impl ProviderClis {
    /// Where provider installs are looked for.
    #[must_use]
    pub fn search_roots(&self) -> SearchRoots {
        match self {
            Self::Installed => SearchRoots::host(),
            Self::Isolated(dir) => SearchRoots::new(dir.clone(), vec![dir.clone()]),
        }
    }

    /// The spawner provider processes start through.
    #[must_use]
    pub fn guard(&self, spawner: Arc<dyn ProcessSpawner>) -> Arc<dyn ProcessSpawner> {
        match self {
            Self::Installed => spawner,
            Self::Isolated(_) => Arc::new(RefuseInstalled {
                inner: spawner,
                installed: SearchRoots::host(),
            }),
        }
    }
}

struct RefuseInstalled {
    inner: Arc<dyn ProcessSpawner>,
    installed: SearchRoots,
}

#[async_trait::async_trait]
impl ProcessSpawner for RefuseInstalled {
    async fn spawn(&self, spec: ProcessSpec) -> AppResult<Arc<dyn PipedProcess>> {
        if self.installed.holds(&spec.program) {
            // Not a panic: probes run in their own tasks, which would swallow it.
            let _ = writeln!(
                std::io::stderr(),
                "refusing to start the installed CLI {}: this run is isolated from them",
                spec.program.display()
            );
            std::process::abort();
        }
        self.inner.spawn(spec).await
    }
}

/// Why a provider CLI is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Caller {
    Status,
    Health,
    Discovery,
    Usage,
    Session,
    SignIn,
    SignOut,
}

/// Records one provider CLI start, so a burst of processes can be traced to its caller.
///
/// `args` must be fixed arguments from a profile: never a prompt, an id or anything a user or
/// a settings file supplied.
pub(crate) fn log_start(
    provider: &ProviderId,
    caller: Caller,
    program: &Path,
    args: &[impl AsRef<str>],
) {
    let args: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    tracing::debug!(
        %provider,
        ?caller,
        program = %program.display(),
        ?args,
        "starting provider CLI"
    );
}
