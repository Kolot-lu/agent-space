//! Coalesce [`crate::AppEvent::PlanChanged`] to at most one event per 250 ms per project.
//!
//! Leading edge publishes immediately. A mutation inside the window schedules one trailing
//! event at the end of the window so the last state always arrives.

use super::lock;
use crate::ports::Clock;
use crate::services::Delay;
use crate::{AppEvent, EventBus};
use kas_domain::ProjectId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use time::{Duration, OffsetDateTime};

const WINDOW: Duration = Duration::milliseconds(250);

struct ProjectWindow {
    published_at: OffsetDateTime,
    pending: bool,
    trailing: bool,
}

/// Leading-plus-trailing throttle keyed by project. Window checks use the injected [`Clock`].
pub(super) struct PlanThrottle {
    clock: Arc<dyn Clock>,
    bus: Arc<dyn EventBus>,
    delay: Arc<dyn Delay>,
    windows: Mutex<HashMap<ProjectId, ProjectWindow>>,
}

impl PlanThrottle {
    pub(super) fn new(
        clock: Arc<dyn Clock>,
        bus: Arc<dyn EventBus>,
        delay: Arc<dyn Delay>,
    ) -> Self {
        Self {
            clock,
            bus,
            delay,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Publishes [`AppEvent::PlanChanged`] or schedules the trailing edge of the current window.
    pub(super) fn notify(self: &Arc<Self>, project: ProjectId) {
        let now = self.clock.now();
        let mut windows = lock(&self.windows);
        match windows.get_mut(&project) {
            Some(window) if now - window.published_at < WINDOW => {
                window.pending = true;
                if !window.trailing {
                    window.trailing = true;
                    drop(windows);
                    self.spawn_trailing(project);
                }
            }
            Some(window) => {
                window.published_at = now;
                window.pending = false;
                drop(windows);
                self.publish(project);
            }
            None => {
                windows.insert(
                    project,
                    ProjectWindow {
                        published_at: now,
                        pending: false,
                        trailing: false,
                    },
                );
                drop(windows);
                self.publish(project);
            }
        }
    }

    fn spawn_trailing(self: &Arc<Self>, project: ProjectId) {
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let throttle = Arc::clone(self);
        handle.spawn(async move {
            throttle.flush_trailing(project).await;
        });
    }

    async fn flush_trailing(self: Arc<Self>, project: ProjectId) {
        loop {
            let Some(wait) = self.remaining(project) else {
                return;
            };
            if !wait.is_zero() {
                self.delay.wait(wait).await;
            }
            if self.try_publish_trailing(project) {
                return;
            }
        }
    }

    fn remaining(&self, project: ProjectId) -> Option<std::time::Duration> {
        let windows = lock(&self.windows);
        let window = windows.get(&project)?;
        if !window.pending {
            return None;
        }
        Some(remaining_std(
            WINDOW - (self.clock.now() - window.published_at),
        ))
    }

    fn try_publish_trailing(&self, project: ProjectId) -> bool {
        let now = self.clock.now();
        let mut windows = lock(&self.windows);
        let Some(window) = windows.get_mut(&project) else {
            return true;
        };
        if !window.pending {
            window.trailing = false;
            return true;
        }
        if now - window.published_at < WINDOW {
            return false;
        }
        window.published_at = now;
        window.pending = false;
        window.trailing = false;
        drop(windows);
        self.publish(project);
        true
    }

    fn publish(&self, project: ProjectId) {
        self.bus.publish(AppEvent::PlanChanged { project });
    }
}

fn remaining_std(left: Duration) -> std::time::Duration {
    if left.is_negative() {
        return std::time::Duration::ZERO;
    }
    let secs = u64::try_from(left.whole_seconds()).unwrap_or(0);
    let nanos = u32::try_from(left.subsec_nanoseconds()).unwrap_or(0);
    std::time::Duration::new(secs, nanos)
}
