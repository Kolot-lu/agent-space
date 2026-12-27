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
            Self::Isolated(_) => {
                let mut installed = SearchRoots::host();
                if let Ok(own) = std::env::current_exe() {
                    installed.leave_out(|dir| is_build_dir(dir, &own));
                }
                Arc::new(RefuseInstalled {
                    inner: spawner,
                    installed,
                })
            }
        }
    }
}

/// Whether `dir` is the cargo output directory of `test_binary`, which lies deeper in it. On
/// Windows cargo adds that directory to `PATH`, so a test's own fake agent would look installed.
fn is_build_dir(dir: &Path, test_binary: &Path) -> bool {
    test_binary
        .parent()
        .is_some_and(|parent| parent != dir && parent.starts_with(dir))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_built_with_the_tests_are_not_installed_clis() {
        let own = Path::new("/repo/target/debug/build/kas/1a2b/out/it-1a2b");
        let path = vec!["/repo/target/debug".into(), "/usr/bin".into()];
        let mut roots = SearchRoots::new("/home/u".into(), path);
        roots.leave_out(|dir| is_build_dir(dir, own));
        assert!(!roots.holds(Path::new("/repo/target/debug/fake-acp-agent")));
        assert!(roots.holds(Path::new("/usr/bin/claude")));
        assert!(roots.holds(Path::new("claude")));
        // A program next to the CLIs is installed itself, not a test.
        assert!(!is_build_dir(
            Path::new("/usr/bin"),
            Path::new("/usr/bin/kas")
        ));
    }
}
