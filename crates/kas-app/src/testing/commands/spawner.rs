//! Scripted [`ProcessSpawner`] over [`FakeProcess`].

use super::runner::{FakeProcess, FakeProcessScript, next_scripted};
use crate::AppResult;
use crate::ports::{PipedProcess, ProcessSpawner, ProcessSpec};
use crate::testing::util::lock;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Scripted [`ProcessSpawner`]: yields one [`FakeProcess`] per queued script and records specs.
#[derive(Default)]
pub struct FakeProcessSpawner {
    scripts: Mutex<VecDeque<FakeProcessScript>>,
    specs: Mutex<Vec<ProcessSpec>>,
    spawned: Mutex<Vec<Arc<FakeProcess>>>,
}

impl FakeProcessSpawner {
    /// Creates an empty spawner (spawn fails until a script is queued).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a process script for the next spawn.
    pub fn push_script(&self, script: FakeProcessScript) {
        lock(&self.scripts).push_back(script);
    }

    /// Specs passed to spawn so far, oldest first.
    #[must_use]
    pub fn specs(&self) -> Vec<ProcessSpec> {
        lock(&self.specs).clone()
    }

    /// Processes spawned so far, in order.
    #[must_use]
    pub fn spawned(&self) -> Vec<Arc<FakeProcess>> {
        lock(&self.spawned).clone()
    }
}

#[async_trait::async_trait]
impl ProcessSpawner for FakeProcessSpawner {
    async fn spawn(&self, spec: ProcessSpec) -> AppResult<Arc<dyn PipedProcess>> {
        lock(&self.specs).push(spec);
        Ok(next_scripted(
            &self.scripts,
            &self.spawned,
            "fake process spawner",
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn output_collects_lines_and_exit_code() {
        let spawner = FakeProcessSpawner::new();
        spawner.push_script(FakeProcessScript {
            lines: vec!["one".to_owned(), "two".to_owned()],
            exit_code: 3,
            ..FakeProcessScript::default()
        });
        let out = spawner
            .output(ProcessSpec::new("tool", "/"), Duration::from_secs(5))
            .await
            .expect("output");
        assert_eq!(out.text, "one\ntwo");
        assert_eq!(out.exit_code, 3);
        assert!(!out.success());
        assert!(spawner.spawned()[0].stdin_closed());
    }

    #[tokio::test]
    async fn output_timeout_kills_the_tree() {
        let spawner = FakeProcessSpawner::new();
        spawner.push_script(FakeProcessScript::hanging(7));
        let err = spawner
            .output(
                ProcessSpec::new("/bin/tool", "/"),
                Duration::from_millis(20),
            )
            .await
            .expect_err("timeout");
        assert!(err.to_string().contains("`tool` timed out"), "{err}");
        assert!(spawner.spawned()[0].was_killed());
    }
}
