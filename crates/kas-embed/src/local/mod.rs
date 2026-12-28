//! Local `fastembed` embedder with lazy model download.

mod kind;
mod legacy;
mod progress;

use crate::error::{EmbedError, into_app_result, local_error};
use crate::lock::lock;
use crate::model::{TextModel, load_fastembed};
use crate::prefix::apply_prefix;
use crate::vector::{empty_output, normalise_batch};
use kas_app::AppResult;
use kas_app::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
use progress::{DownloadProgressHook, cache_bytes};

pub use kind::LocalModel;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Mutex as AsyncMutex;

pub use progress::DownloadProgressHook as LocalDownloadProgress;

/// Whether this build has a local model. Intel Macs do not: ONNX Runtime has no build for them.
pub const LOCAL_MODEL_AVAILABLE: bool = cfg!(not(all(target_os = "macos", target_arch = "x86_64")));

pub(crate) const NO_LOCAL_MODEL: &str = "this computer has no local embedding model";

/// Texts per ONNX run; small batches keep the inference arena small.
const LOCAL_BATCH: usize = 8;
const DEFAULT_THREADS: usize = 4;
const IDLE_UNLOAD: Duration = Duration::from_mins(2);

/// Settings for [`LocalEmbedder`].
#[derive(Debug, Clone)]
pub struct LocalEmbedderConfig {
    /// Directory that stores downloaded model files.
    pub cache_dir: PathBuf,
    /// Which local model to load.
    pub model: LocalModel,
    /// ONNX intra-op thread count (0 uses 4).
    pub threads: usize,
}

type ModelLoader = Arc<dyn Fn(usize) -> Result<Arc<dyn TextModel>, EmbedError> + Send + Sync>;

/// Offline embedder backed by a local ONNX model.
pub struct LocalEmbedder {
    config: LocalEmbedderConfig,
    loader: ModelLoader,
    available: bool,
    threads: AtomicUsize,
    idle: Duration,
    loaded: Mutex<Option<Arc<dyn TextModel>>>,
    last_used: Mutex<Option<Instant>>,
    load_gate: AsyncMutex<()>,
    status: Mutex<EmbedderStatus>,
    loaded_once: AtomicBool,
    download_done: AtomicU64,
    progress: Mutex<Option<DownloadProgressHook>>,
}

impl LocalEmbedder {
    /// Creates a lazy embedder. Nothing is downloaded or loaded until the first [`Embedder::embed`].
    #[must_use]
    pub fn new(config: LocalEmbedderConfig) -> Self {
        let cache_dir = config.cache_dir.clone();
        let model = config.model;
        let loader = Arc::new(move |threads| load_fastembed(&cache_dir, model, threads));
        let mut embedder = Self::with_loader(config, loader);
        embedder.available = LOCAL_MODEL_AVAILABLE;
        embedder
    }

    /// Turns this embedder into the one of a computer with no local model: nothing is ever
    /// downloaded or loaded.
    #[must_use]
    pub fn without_model(mut self) -> Self {
        self.available = false;
        self
    }

    /// Whether there is a local model to load.
    #[must_use]
    pub fn is_available(&self) -> bool {
        self.available
    }

    /// Test constructor that injects a [`TextModel`] loader.
    #[must_use]
    pub(crate) fn with_loader(mut config: LocalEmbedderConfig, loader: ModelLoader) -> Self {
        config.threads = normalised_threads(config.threads);
        let threads = config.threads;
        Self {
            config,
            loader,
            available: true,
            threads: AtomicUsize::new(threads),
            idle: IDLE_UNLOAD,
            loaded: Mutex::new(None),
            last_used: Mutex::new(None),
            load_gate: AsyncMutex::new(()),
            status: Mutex::new(EmbedderStatus::NotDownloaded),
            loaded_once: AtomicBool::new(false),
            download_done: AtomicU64::new(0),
            progress: Mutex::new(None),
        }
    }

    /// Sets the ONNX thread count used the next time the model is loaded.
    ///
    /// A loaded model keeps the count it was started with. `0` restores the default of 4.
    pub fn set_threads(&self, threads: usize) {
        self.threads
            .store(normalised_threads(threads), Ordering::SeqCst);
    }

    /// Drops the loaded model when it has been idle longer than the unload period.
    ///
    /// Status stays [`EmbedderStatus::Ready`] while the files remain on disk. The next
    /// [`Embedder::embed`] loads the model again.
    pub fn release_if_idle(&self) {
        self.maybe_unload();
    }

    /// Drops the loaded model now (and its inference memory); the next embed loads it again.
    pub fn release(&self) {
        *lock(&self.loaded) = None;
        *lock(&self.last_used) = None;
    }

    /// Shortens the idle unload period. Tests only.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn with_idle(mut self, idle: Duration) -> Self {
        self.idle = idle;
        self
    }

    /// Whether the ONNX session is currently held in memory.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        lock(&self.loaded).is_some()
    }

    fn set_status(&self, status: EmbedderStatus) {
        *lock(&self.status) = status.clone();
        if let Some(hook) = lock(&self.progress).clone() {
            hook(status);
        }
    }

    fn report_download(&self) {
        let total = self.config.model.download_bytes();
        let folder = self.config.cache_dir.join(self.config.model.cache_folder());
        let present = cache_bytes(&folder).saturating_sub(legacy::legacy_bytes(&folder));
        let done = download_done(present, total);
        self.download_done.store(done, Ordering::SeqCst);
        self.set_status(EmbedderStatus::Downloading {
            done,
            total: Some(total),
        });
    }

    fn current_status(&self) -> EmbedderStatus {
        lock(&self.status).clone()
    }

    fn current_threads(&self) -> usize {
        normalised_threads(self.threads.load(Ordering::SeqCst))
    }

    fn cached_model(&self) -> Option<Arc<dyn TextModel>> {
        lock(&self.loaded).clone()
    }

    fn maybe_unload(&self) {
        let Some(at) = *lock(&self.last_used) else {
            return;
        };
        if at.elapsed() < self.idle {
            return;
        }
        *lock(&self.loaded) = None;
        *lock(&self.last_used) = None;
    }

    fn mark_used(&self) {
        *lock(&self.last_used) = Some(Instant::now());
    }

    async fn ensure_loaded(&self) -> Result<Arc<dyn TextModel>, EmbedError> {
        if !self.available {
            return Err(local_error(NO_LOCAL_MODEL));
        }
        self.maybe_unload();
        if let Some(model) = self.cached_model() {
            return Ok(model);
        }
        let _gate = self.load_gate.lock().await;
        self.maybe_unload();
        if let Some(model) = self.cached_model() {
            return Ok(model);
        }
        self.load_now().await
    }

    async fn load_now(&self) -> Result<Arc<dyn TextModel>, EmbedError> {
        let watching = !self.loaded_once.load(Ordering::SeqCst);
        if watching {
            self.report_download();
        }
        let loader = Arc::clone(&self.loader);
        let threads = self.current_threads();
        let load = tokio::task::spawn_blocking(move || loader(threads));
        let outcome = if watching {
            self.await_load(load).await
        } else {
            load.await
                .map_err(|_| local_error("local embedding model load was cancelled"))?
        };
        match outcome {
            Ok(model) => {
                *lock(&self.loaded) = Some(Arc::clone(&model));
                self.mark_used();
                self.loaded_once.store(true, Ordering::SeqCst);
                self.set_status(EmbedderStatus::Ready);
                self.drop_legacy_files().await;
                Ok(model)
            }
            Err(error) => {
                self.set_status(EmbedderStatus::Failed {
                    reason: error.to_string(),
                });
                Err(error)
            }
        }
    }

    /// Removes the old full-precision Gemma files once the current model has loaded.
    async fn drop_legacy_files(&self) {
        if self.config.model != LocalModel::EmbeddingGemma300M {
            return;
        }
        let folder = self.config.cache_dir.join(self.config.model.cache_folder());
        // Best effort: a failed join only leaves the old files on disk.
        let _ = tokio::task::spawn_blocking(move || legacy::remove_legacy(&folder)).await;
    }

    async fn embed_loaded(
        &self,
        texts: &[String],
        mode: EmbedMode,
    ) -> Result<Vec<Vec<f32>>, EmbedError> {
        let model = self.ensure_loaded().await?;
        self.mark_used();
        let prepared: Vec<String> = texts
            .iter()
            .map(|text| apply_prefix(self.config.model, mode, text))
            .collect();
        let dim = self.config.model.embed_model().dim;
        let mut output = Vec::with_capacity(prepared.len());
        for batch in prepared.chunks(LOCAL_BATCH) {
            let model = Arc::clone(&model);
            let batch = batch.to_vec();
            match tokio::task::spawn_blocking(move || model.embed(batch)).await {
                Ok(Ok(vectors)) => output.extend(vectors),
                Ok(Err(error)) => return Err(self.fail(error)),
                Err(_) => {
                    return Err(self.fail(local_error("local embedding inference was cancelled")));
                }
            }
        }
        self.mark_used();
        match normalise_batch(output, texts.len(), dim) {
            Ok(vectors) => {
                self.set_status(EmbedderStatus::Ready);
                Ok(vectors)
            }
            Err(error) => Err(self.fail(error)),
        }
    }

    fn fail(&self, error: EmbedError) -> EmbedError {
        self.set_status(EmbedderStatus::Failed {
            reason: error.to_string(),
        });
        error
    }
}

#[async_trait::async_trait]
impl Embedder for LocalEmbedder {
    fn model(&self) -> EmbedModel {
        self.config.model.embed_model()
    }

    async fn status(&self) -> EmbedderStatus {
        if !self.available {
            return EmbedderStatus::Unavailable;
        }
        self.maybe_unload();
        match self.current_status() {
            EmbedderStatus::Downloading { .. } => {
                let total = self.config.model.download_bytes();
                EmbedderStatus::Downloading {
                    done: download_done(self.download_done.load(Ordering::SeqCst), total),
                    total: Some(total),
                }
            }
            status @ (EmbedderStatus::Ready | EmbedderStatus::Failed { .. }) => status,
            EmbedderStatus::Disabled
            | EmbedderStatus::NotDownloaded
            | EmbedderStatus::Unavailable => EmbedderStatus::NotDownloaded,
        }
    }

    async fn embed(&self, texts: &[String], mode: EmbedMode) -> AppResult<Vec<Vec<f32>>> {
        if let Some(empty) = empty_output(texts) {
            return Ok(empty);
        }
        into_app_result(self.embed_loaded(texts, mode).await)
    }
}

fn normalised_threads(threads: usize) -> usize {
    if threads == 0 {
        DEFAULT_THREADS
    } else {
        threads
    }
}

pub(super) fn download_done(done: u64, total: u64) -> u64 {
    done.min(total)
}

#[cfg(test)]
mod progress_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_idle;
