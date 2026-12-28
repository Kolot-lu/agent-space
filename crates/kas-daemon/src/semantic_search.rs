//! Device-wide semantic-search snapshot, switch and status events.

use crate::memory_settings::{local_embedder_config, save_semantic_search};
use kas_app::ports::{Embedder, EmbedderStatus, StorageScanner};
use kas_app::{AppEvent, EventBus, SemanticModelInfo, SemanticSearchStatus};
use kas_embed::SwitchableEmbedder;
use kas_runtime::FsStorageScanner;
use kas_server::{GetSemanticSearch, SetSemanticSearch};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PROGRESS_GAP: Duration = Duration::from_secs(1);
const PROGRESS_STEP: u8 = 5;
const WATCH_FALLBACK: Duration = Duration::from_secs(30);

type SwitchKey = (bool, EmbedderStatus);

/// Builds the UI get/set callbacks and starts the status publisher.
pub(crate) fn wire_semantic_search(
    data_dir: PathBuf,
    embedder: Arc<SwitchableEmbedder>,
    bus: Arc<dyn EventBus>,
) -> (SetSemanticSearch, GetSemanticSearch) {
    spawn_status_watch(data_dir.clone(), Arc::clone(&embedder), Arc::clone(&bus));
    (
        set_callback(data_dir.clone(), Arc::clone(&embedder), bus),
        get_callback(data_dir, embedder),
    )
}

fn set_callback(
    data_dir: PathBuf,
    embedder: Arc<SwitchableEmbedder>,
    bus: Arc<dyn EventBus>,
) -> SetSemanticSearch {
    Arc::new(move |enabled| {
        let data_dir = data_dir.clone();
        let embedder = Arc::clone(&embedder);
        let bus = Arc::clone(&bus);
        Box::pin(async move {
            save_semantic_search(&data_dir, enabled)
                .map_err(|err| kas_app::AppError::Provider(err.to_string()))?;
            embedder.set_enabled(enabled);
            if enabled {
                let retry = Arc::clone(&embedder);
                tokio::spawn(async move {
                    let _ = retry.prepare().await;
                });
                wait_until_leaving_failed(&embedder).await;
            }
            let status = snapshot(&data_dir, &embedder).await?;
            bus.publish(AppEvent::SemanticSearchChanged {
                status: status.clone(),
            });
            Ok(status)
        })
    })
}

fn get_callback(data_dir: PathBuf, embedder: Arc<SwitchableEmbedder>) -> GetSemanticSearch {
    Arc::new(move || {
        let data_dir = data_dir.clone();
        let embedder = Arc::clone(&embedder);
        Box::pin(async move { snapshot(&data_dir, &embedder).await })
    })
}

async fn snapshot(
    data_dir: &Path,
    embedder: &SwitchableEmbedder,
) -> kas_app::AppResult<SemanticSearchStatus> {
    let enabled = embedder.is_enabled();
    Ok(SemanticSearchStatus {
        enabled,
        embedder: embedder.status().await,
        model: model_info(data_dir).await,
    })
}

async fn model_info(data_dir: &Path) -> SemanticModelInfo {
    let config = local_embedder_config(data_dir);
    let location = absolute_path(&config.cache_dir);
    let probe = if config.cache_dir.exists() {
        config.cache_dir.clone()
    } else {
        data_dir.to_path_buf()
    };
    let (disk_free_bytes, _) = FsStorageScanner::new().volume_space(&probe).await;
    let model = config.model;
    SemanticModelInfo {
        name: model.display_name().to_owned(),
        download_bytes: model.download_bytes(),
        location,
        disk_free_bytes,
    }
}

fn absolute_path(path: &Path) -> String {
    std::path::absolute(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string()
}

async fn wait_until_leaving_failed(embedder: &SwitchableEmbedder) {
    for _ in 0..40 {
        match embedder.status().await {
            EmbedderStatus::Failed { .. } | EmbedderStatus::NotDownloaded => {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            _ => return,
        }
    }
}

fn spawn_status_watch(
    data_dir: PathBuf,
    embedder: Arc<SwitchableEmbedder>,
    bus: Arc<dyn EventBus>,
) {
    let throttle = Arc::new(Mutex::new(ProgressThrottle::default()));
    let hook_dir = data_dir.clone();
    let hook_embedder = Arc::clone(&embedder);
    let hook_bus = Arc::clone(&bus);
    let hook_throttle = Arc::clone(&throttle);
    embedder.set_progress_hook(Arc::new(move |_status| {
        let data_dir = hook_dir.clone();
        let embedder = Arc::clone(&hook_embedder);
        let bus = Arc::clone(&hook_bus);
        let throttle = Arc::clone(&hook_throttle);
        tokio::spawn(async move {
            publish_if_due(&data_dir, &embedder, &bus, &throttle).await;
        });
    }));
    tokio::spawn(watch_loop(data_dir, embedder, bus, throttle));
}

async fn watch_loop(
    data_dir: PathBuf,
    embedder: Arc<SwitchableEmbedder>,
    bus: Arc<dyn EventBus>,
    throttle: Arc<Mutex<ProgressThrottle>>,
) {
    let mut last = switch_key(&embedder).await;
    loop {
        let notified = embedder.notified();
        tokio::select! {
            () = notified => {}
            () = tokio::time::sleep(WATCH_FALLBACK) => {}
        }
        let key = switch_key(&embedder).await;
        if last != key {
            publish_if_due(&data_dir, &embedder, &bus, &throttle).await;
            last = key;
        }
    }
}

async fn switch_key(embedder: &SwitchableEmbedder) -> SwitchKey {
    (embedder.is_enabled(), embedder.status().await)
}

async fn publish_if_due(
    data_dir: &Path,
    embedder: &SwitchableEmbedder,
    bus: &Arc<dyn EventBus>,
    throttle: &Mutex<ProgressThrottle>,
) {
    let Ok(status) = snapshot(data_dir, embedder).await else {
        return;
    };
    let due = throttle
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .allow(&status.embedder, Instant::now());
    if due {
        bus.publish(AppEvent::SemanticSearchChanged { status });
    }
}

/// Rate-limits download samples: at most once per second, and on every 5 %.
#[derive(Default)]
pub(crate) struct ProgressThrottle {
    at: Option<Instant>,
    percent: u8,
    kind: Option<StatusKind>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusKind {
    Disabled,
    NotDownloaded,
    Downloading,
    Ready,
    Failed,
}

impl ProgressThrottle {
    pub(crate) fn allow(&mut self, status: &EmbedderStatus, now: Instant) -> bool {
        let next = status_kind(status);
        if self.kind != Some(next) {
            self.kind = Some(next);
            self.at = Some(now);
            self.percent = download_percent(status);
            return true;
        }
        if next != StatusKind::Downloading {
            return false;
        }
        let percent = download_percent(status);
        let stepped = percent >= self.percent.saturating_add(PROGRESS_STEP);
        let timed = self
            .at
            .is_none_or(|at| now.duration_since(at) >= PROGRESS_GAP);
        if !(stepped || timed) {
            return false;
        }
        self.at = Some(now);
        self.percent = percent;
        true
    }
}

fn status_kind(status: &EmbedderStatus) -> StatusKind {
    match status {
        EmbedderStatus::Disabled | EmbedderStatus::Unavailable => StatusKind::Disabled,
        EmbedderStatus::NotDownloaded => StatusKind::NotDownloaded,
        EmbedderStatus::Downloading { .. } => StatusKind::Downloading,
        EmbedderStatus::Ready => StatusKind::Ready,
        EmbedderStatus::Failed { .. } => StatusKind::Failed,
    }
}

fn download_percent(status: &EmbedderStatus) -> u8 {
    match status {
        EmbedderStatus::Downloading {
            done,
            total: Some(total),
        } if *total > 0 => u8::try_from((*done).saturating_mul(100) / *total).unwrap_or(100),
        _ => 0,
    }
}

#[cfg(test)]
mod tests;
