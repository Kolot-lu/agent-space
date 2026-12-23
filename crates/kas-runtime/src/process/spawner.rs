//! [`ProcessSpawner`] over [`ProcessRunner`], with a registry of live trees for shutdown.

use super::process_child::ProcessChild;
use super::runner::{ProcessRunner, SpawnOptions};
use kas_app::{AppResult, PipedProcess, ProcessSpawner, ProcessSpec, RunningProcess};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// Spawns provider processes in their own process group and kills whole trees.
///
/// Clones share one registry of live children, so [`Self::kill_all`] reaches every process any
/// clone started.
#[derive(Default, Clone)]
pub struct ProcessTreeSpawner {
    runner: ProcessRunner,
    live: Arc<LiveTrees>,
}

#[derive(Default)]
struct LiveTrees {
    next: AtomicU64,
    children: Mutex<HashMap<u64, Weak<ProcessChild>>>,
}

impl LiveTrees {
    fn insert(&self, child: &Arc<ProcessChild>) {
        let key = self.next.fetch_add(1, Ordering::Relaxed);
        let mut children = self
            .children
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        children.retain(|_, weak| weak.strong_count() > 0);
        children.insert(key, Arc::downgrade(child));
    }

    fn snapshot(&self) -> Vec<Arc<ProcessChild>> {
        self.children
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .filter_map(Weak::upgrade)
            .collect()
    }
}

impl std::fmt::Debug for ProcessTreeSpawner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessTreeSpawner")
            .field("live", &self.live_count())
            .finish()
    }
}

impl ProcessTreeSpawner {
    /// Creates a spawner with an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Kills every tree this spawner (or a clone) started whose handle is still held.
    ///
    /// Trees are killed concurrently; returns when all are done (at most about
    /// [`crate::KILL_TREE_GRACE`]). Used on daemon shutdown and before a restart.
    pub async fn kill_all(&self) {
        let live = self.live.snapshot();
        futures_util::future::join_all(live.iter().map(RunningProcess::kill_tree)).await;
    }

    /// Number of children whose handle is still held (tests, diagnostics).
    #[must_use]
    pub fn live_count(&self) -> usize {
        self.live.snapshot().len()
    }
}

#[async_trait::async_trait]
impl ProcessSpawner for ProcessTreeSpawner {
    async fn spawn(&self, spec: ProcessSpec) -> AppResult<Arc<dyn PipedProcess>> {
        let env: Vec<(&str, &str)> = spec
            .env
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let handle = self
            .runner
            .spawn_with(
                &spec.program,
                &spec.args,
                &spec.cwd,
                &env,
                SpawnOptions::new(spec.stdin, spec.output),
            )
            .await?;
        let child = Arc::new(ProcessChild::new(handle));
        self.live.insert(&child);
        Ok(child)
    }
}
