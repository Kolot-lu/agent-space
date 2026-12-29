//! Fake [`InstallPlanner`] and [`ArtifactFetcher`] for setup-service tests.

use crate::AppResult;
use crate::ports::{
    Artifact, ArtifactFetcher, CancelFlag, InstallPlan, InstallPlanner, InstallProgress,
    InstallStep, Unpack, Verify,
};
use crate::testing::util::lock;
use kas_domain::ProviderId;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::oneshot;

/// Scripted planner that returns a fixed plan (or an error).
#[derive(Default)]
pub struct FakeInstallPlanner {
    plan: Mutex<Option<InstallPlan>>,
    error: Mutex<Option<String>>,
    adapter: Mutex<Option<InstallPlan>>,
    block: Mutex<Option<oneshot::Receiver<()>>>,
}

impl FakeInstallPlanner {
    /// Empty planner; tests set a plan before calling install.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the plan returned by [`InstallPlanner::latest`].
    pub fn set_plan(&self, plan: InstallPlan) {
        *lock(&self.plan) = Some(plan);
        *lock(&self.error) = None;
    }

    /// Sets the plan returned by [`InstallPlanner::adapter`].
    pub fn set_adapter_plan(&self, plan: InstallPlan) {
        *lock(&self.adapter) = Some(plan);
    }

    /// Forces [`InstallPlanner::latest`] to fail.
    pub fn set_error(&self, message: impl Into<String>) {
        *lock(&self.error) = Some(message.into());
    }

    /// Makes the next [`InstallPlanner::latest`] wait until the returned sender is used.
    pub fn block_latest(&self) -> oneshot::Sender<()> {
        let (sender, receiver) = oneshot::channel();
        *lock(&self.block) = Some(receiver);
        sender
    }
}

#[async_trait::async_trait]
impl InstallPlanner for FakeInstallPlanner {
    async fn adapter(&self, provider: &ProviderId) -> AppResult<InstallPlan> {
        lock(&self.adapter)
            .clone()
            .ok_or_else(|| crate::AppError::Validation(format!("no adapter for `{provider}`")))
    }

    async fn latest(&self, provider: &ProviderId) -> AppResult<InstallPlan> {
        let blocked = lock(&self.block).take();
        if let Some(receiver) = blocked {
            let _ = receiver.await;
        }
        if let Some(message) = lock(&self.error).clone() {
            return Err(crate::AppError::Provider(message));
        }
        lock(&self.plan)
            .clone()
            .ok_or_else(|| crate::AppError::Validation(format!("no install plan for `{provider}`")))
    }
}

/// Behaviour knobs for [`FakeArtifactFetcher`].
#[derive(Debug, Clone, Default)]
pub struct FakeFetchScript {
    /// Fail after writing a partial file.
    pub fail_message: Option<String>,
    /// Sleep while downloading so cancel can win.
    pub delay: Option<Duration>,
    /// Relative path (under the version dir) written for each artifact.
    pub write_entry: Option<PathBuf>,
}

/// In-memory fetcher that writes a tiny executable and reports progress.
#[derive(Default)]
pub struct FakeArtifactFetcher {
    script: Mutex<FakeFetchScript>,
    texts: Mutex<std::collections::HashMap<String, String>>,
    fetched: Mutex<Vec<String>>,
}

impl FakeArtifactFetcher {
    /// Fetcher that writes each artifact's `dest` path with no delay.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces fetch behaviour.
    pub fn set_script(&self, script: FakeFetchScript) {
        *lock(&self.script) = script;
    }

    /// URLs of the artifacts [`ArtifactFetcher::fetch`] was asked for, oldest first.
    #[must_use]
    pub fn fetched(&self) -> Vec<String> {
        lock(&self.fetched).clone()
    }

    /// Registers a small document returned by [`ArtifactFetcher::get_text`].
    pub fn set_text(&self, url: &str, body: impl Into<String>) {
        lock(&self.texts).insert(url.to_owned(), body.into());
    }
}

#[async_trait::async_trait]
impl ArtifactFetcher for FakeArtifactFetcher {
    async fn get_text(&self, url: &str) -> AppResult<String> {
        lock(&self.texts)
            .get(url)
            .cloned()
            .ok_or_else(|| crate::AppError::Runtime(format!("no fixture text for {url}")))
    }

    async fn fetch(
        &self,
        artifact: &Artifact,
        version_dir: &Path,
        progress: &(dyn Fn(InstallProgress) + Send + Sync),
        cancel: &CancelFlag,
    ) -> AppResult<()> {
        let script = lock(&self.script).clone();
        lock(&self.fetched).push(artifact.url.clone());
        progress(InstallProgress {
            step: InstallStep::Download,
            done_bytes: 0,
            total_bytes: Some(4),
        });
        if let Some(delay) = script.delay {
            let steps = 4;
            for step in 1..=steps {
                if cancel.is_cancelled() {
                    return Err(crate::AppError::Validation("install cancelled".into()));
                }
                tokio::time::sleep(delay / steps).await;
                progress(InstallProgress {
                    step: InstallStep::Download,
                    done_bytes: u64::from(step),
                    total_bytes: Some(u64::from(steps)),
                });
            }
        } else {
            progress(InstallProgress {
                step: InstallStep::Download,
                done_bytes: 4,
                total_bytes: Some(4),
            });
        }
        if cancel.is_cancelled() {
            return Err(crate::AppError::Validation("install cancelled".into()));
        }
        if let Some(message) = script.fail_message {
            return Err(crate::AppError::Runtime(message));
        }
        progress(InstallProgress {
            step: InstallStep::Verify,
            done_bytes: 4,
            total_bytes: Some(4),
        });
        progress(InstallProgress {
            step: InstallStep::Unpack,
            done_bytes: 4,
            total_bytes: Some(4),
        });
        let dest = script.write_entry.unwrap_or_else(|| artifact.dest.clone());
        let path = version_dir.join(dest);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| {
                crate::AppError::Runtime(format!("create {}: {source}", parent.display()))
            })?;
        }
        std::fs::write(&path, b"fake").map_err(|source| {
            crate::AppError::Runtime(format!("write {}: {source}", path.display()))
        })?;
        let _ = (artifact.verify.clone(), artifact.unpack);
        Ok(())
    }
}

/// Builds a one-artifact plan pointing at `entry` under the version directory.
#[must_use]
pub fn sample_plan(provider: ProviderId, version: &str, entry: &str) -> InstallPlan {
    InstallPlan {
        provider,
        version: version.to_owned(),
        artifacts: vec![Artifact {
            url: "https://example.test/pkg".into(),
            size: Some(4),
            verify: Verify::HttpsOnly,
            unpack: Unpack::Executable,
            dest: PathBuf::from(entry),
        }],
        entry: PathBuf::from(entry),
    }
}
