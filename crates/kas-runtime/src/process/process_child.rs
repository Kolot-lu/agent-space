//! [`RunningProcess`] / [`PipedProcess`] over [`ChildHandle`], shared by commands and agents.

use super::child::ChildHandle;
use kas_app::{AppResult, PipedProcess, RunningProcess};
use std::sync::Mutex;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// A spawned child behind the app ports, with tree RSS sampling.
pub(crate) struct ProcessChild {
    child: ChildHandle,
    /// `None` when `sysinfo` failed to initialize; RSS queries then return `None`.
    rss: Mutex<Option<System>>,
}

impl ProcessChild {
    pub(crate) fn new(child: ChildHandle) -> Self {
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
        Ok(self.child.wait_code().await?)
    }

    async fn kill_tree(&self) -> AppResult<()> {
        self.child.kill_tree().await?;
        Ok(())
    }

    fn tree_rss_bytes(&self) -> Option<u64> {
        self.tree_rss_bytes_inner()
    }
}

#[async_trait::async_trait]
impl PipedProcess for ProcessChild {
    async fn write_stdin(&self, bytes: &[u8]) -> AppResult<()> {
        Ok(self.child.write_stdin(bytes).await?)
    }

    async fn close_stdin(&self) -> AppResult<()> {
        self.child.close_stdin().await;
        Ok(())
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
