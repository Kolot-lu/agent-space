//! [`CommandRunner`] over [`ProcessRunner`].

use crate::RuntimeError;
use crate::process::{ChildHandle, ProcessRunner};
use kas_app::{AppResult, CommandRunner, RunningProcess};
use std::path::Path;
use std::sync::Mutex;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// Spawns command processes through the shared [`ProcessRunner`].
#[derive(Debug, Default, Clone)]
pub struct ProcessCommandRunner {
    runner: ProcessRunner,
}

impl ProcessCommandRunner {
    /// Creates a runner that reuses [`ProcessRunner`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            runner: ProcessRunner::new(),
        }
    }
}

#[async_trait::async_trait]
impl CommandRunner for ProcessCommandRunner {
    async fn spawn(
        &self,
        argv: &[String],
        cwd: &Path,
        env: &[(String, String)],
    ) -> AppResult<Box<dyn RunningProcess>> {
        let (program, rest) = split_argv(argv)?;
        let env_refs: Vec<(&str, &str)> = env
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let child = self.runner.spawn(program, rest, cwd, &env_refs).await?;
        Ok(Box::new(ProcessChild::new(child)))
    }
}

fn split_argv(argv: &[String]) -> AppResult<(&str, &[String])> {
    let (program, rest) = argv
        .split_first()
        .ok_or_else(|| RuntimeError::message("command argv must not be empty"))?;
    if program.is_empty() {
        return Err(RuntimeError::message("command program must not be empty").into());
    }
    Ok((program.as_str(), rest))
}

struct ProcessChild {
    child: ChildHandle,
    /// `None` when `sysinfo` failed to initialize; RSS queries then return `None`.
    rss: Mutex<Option<System>>,
}

impl ProcessChild {
    fn new(child: ChildHandle) -> Self {
        Self {
            child,
            rss: Mutex::new(System::new().ok()),
        }
    }

    fn tree_rss_bytes_inner(&self) -> Option<u64> {
        let mut guard = self
            .rss
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let system = guard.as_mut()?;
        let root = Pid::from_u32(self.child.pid());
        // Parent PIDs come with a bare process list refresh; then refresh memory only for the tree.
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let tree = collect_descendant_pids(system, root);
        if tree.is_empty() {
            return None;
        }
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&tree),
            true,
            ProcessRefreshKind::nothing().with_memory(),
        );
        let mut total = 0_u64;
        let mut any = false;
        for pid in &tree {
            if let Some(process) = system.process(*pid) {
                total = total.saturating_add(process.memory());
                any = true;
            }
        }
        any.then_some(total)
    }
}

#[async_trait::async_trait]
impl RunningProcess for ProcessChild {
    fn pid(&self) -> Option<u32> {
        Some(self.child.pid())
    }

    async fn next_line(&self) -> Option<String> {
        self.child.next_line().await.map(|line| line.text)
    }

    async fn wait(&self) -> AppResult<i32> {
        match self.child.wait().await? {
            Some(code) => Ok(code),
            // ChildHandle does not expose the Unix signal number; treat as unknown.
            None => Ok(1),
        }
    }

    async fn kill_tree(&self) -> AppResult<()> {
        self.child.kill_tree().await?;
        Ok(())
    }

    fn tree_rss_bytes(&self) -> Option<u64> {
        self.tree_rss_bytes_inner()
    }
}

fn collect_descendant_pids(system: &System, root: Pid) -> Vec<Pid> {
    let mut tree = vec![root];
    let mut index = 0;
    while index < tree.len() {
        let parent = tree[index];
        index += 1;
        for (candidate, process) in system.processes() {
            if process.parent() == Some(parent) && !tree.contains(candidate) {
                tree.push(*candidate);
            }
        }
    }
    tree
}
