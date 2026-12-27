//! Index progress events: at most one per gap while a project embeds, and always the last one.

use kas_app::services::MemoryService;
use kas_app::{AppEvent, Deps};
use kas_domain::ProjectId;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const PROGRESS_GAP: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct Progress {
    published_at: HashMap<ProjectId, Instant>,
    /// A batch was stored after the last event of the project whose turn it is.
    held_back: bool,
}

impl Progress {
    pub(super) async fn batch_stored(
        &mut self,
        memory: &MemoryService,
        deps: &Deps,
        project: ProjectId,
    ) {
        self.held_back = self
            .published_at
            .get(&project)
            .is_some_and(|at| at.elapsed() < PROGRESS_GAP);
        if !self.held_back {
            self.publish(memory, deps, project).await;
        }
    }

    /// Publishes what the gap held back; call it when `project`'s turn ends.
    pub(super) async fn flush(&mut self, memory: &MemoryService, deps: &Deps, project: ProjectId) {
        if std::mem::take(&mut self.held_back) {
            self.publish(memory, deps, project).await;
        }
    }

    async fn publish(&mut self, memory: &MemoryService, deps: &Deps, project: ProjectId) {
        match memory.vector_coverage(project).await {
            Ok((embedded, total)) => {
                deps.bus.publish(AppEvent::MemoryIndexProgress {
                    project,
                    embedded,
                    total,
                });
                self.published_at.insert(project, Instant::now());
            }
            Err(err) => tracing::warn!(
                project = %project,
                error = %err,
                "embed progress could not read vector coverage"
            ),
        }
    }
}
