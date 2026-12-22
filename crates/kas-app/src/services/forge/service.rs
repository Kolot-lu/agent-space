//! [`ForgeService`] construction and shared handles.

use super::context::Ctx;
use crate::ports::{ForgeClient, ForgeLinkRepo};
use crate::services::review::ReviewService;
use crate::{AppError, AppResult, Delay, Deps, SecretsService, TaskService};
use kas_domain::{ForgeKind, ProjectId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use tokio::task::JoinHandle;

/// One [`ForgeClient`] per forge kind, chosen by the project's connection.
#[derive(Clone)]
pub struct ForgeClients {
    github: Arc<dyn ForgeClient>,
    gitlab: Arc<dyn ForgeClient>,
}

impl ForgeClients {
    /// Clients for GitHub and GitLab.
    #[must_use]
    pub fn new(github: Arc<dyn ForgeClient>, gitlab: Arc<dyn ForgeClient>) -> Self {
        Self { github, gitlab }
    }

    /// The same client for both kinds (tests).
    #[must_use]
    pub fn single(client: Arc<dyn ForgeClient>) -> Self {
        Self {
            github: Arc::clone(&client),
            gitlab: client,
        }
    }

    pub(super) fn get(&self, kind: ForgeKind) -> Arc<dyn ForgeClient> {
        match kind {
            ForgeKind::GitHub => Arc::clone(&self.github),
            ForgeKind::GitLab => Arc::clone(&self.gitlab),
        }
    }
}

/// Forge integration: one poller per connected project plus the approve hook.
pub struct ForgeService {
    pub(super) deps: Deps,
    pub(super) links: Arc<dyn ForgeLinkRepo>,
    pub(super) secrets: Arc<SecretsService>,
    pub(super) clients: ForgeClients,
    pub(super) tasks: TaskService,
    pub(super) delay: Arc<dyn Delay>,
    review: Mutex<Option<Arc<ReviewService>>>,
    pollers: Mutex<HashMap<ProjectId, JoinHandle<()>>>,
    pub(super) self_weak: Weak<Self>,
}

impl ForgeService {
    /// Builds the service. Bind [`ReviewService`] after with [`Self::bind_review`].
    #[must_use]
    pub fn new(
        deps: Deps,
        links: Arc<dyn ForgeLinkRepo>,
        secrets: Arc<SecretsService>,
        clients: ForgeClients,
        delay: Arc<dyn Delay>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|weak| Self {
            tasks: TaskService::new(deps.clone()),
            deps,
            links,
            secrets,
            clients,
            delay,
            review: Mutex::new(None),
            pollers: Mutex::new(HashMap::new()),
            self_weak: weak.clone(),
        })
    }

    /// Binds review so merged pull requests can finish tasks and notes reach the coordinator.
    pub fn bind_review(&self, review: Arc<ReviewService>) {
        *crate::services::lock(&self.review) = Some(review);
    }

    /// Tells the project coordinator; the text is scrubbed of the token first.
    pub(super) async fn tell(&self, ctx: &Ctx, body: &str) -> AppResult<()> {
        self.review()?
            .notify_coordinator(ctx.id(), ctx.scrub(body))
            .await;
        Ok(())
    }

    pub(super) fn review(&self) -> AppResult<Arc<ReviewService>> {
        let bound = crate::services::lock(&self.review).clone();
        bound.ok_or_else(|| AppError::Runtime("forge review is not bound".into()))
    }

    pub(super) fn track(&self, project: ProjectId, handle: JoinHandle<()>) {
        if let Some(old) = crate::services::lock(&self.pollers).insert(project, handle) {
            old.abort();
        }
    }

    pub(super) fn untrack(&self, project: ProjectId) {
        if let Some(handle) = crate::services::lock(&self.pollers).remove(&project) {
            handle.abort();
        }
    }

    /// Whether a poller task is currently running for `project`.
    #[must_use]
    pub fn is_polling(&self, project: ProjectId) -> bool {
        crate::services::lock(&self.pollers)
            .get(&project)
            .is_some_and(|handle| !handle.is_finished())
    }

    /// Stops every poller (daemon shutdown).
    pub fn shutdown(&self) {
        for (_, handle) in crate::services::lock(&self.pollers).drain() {
            handle.abort();
        }
    }
}
