//! [`AutonomyService`] get/set/pause/resume.

use super::budget::{elapsed_minutes, guidance_line, stored_tokens};
use crate::ports::{AutonomyRepo, FeedRepo, MessageDeliverer};
use crate::services::lock;
use crate::services::usage::event_tokens;
use crate::{AppResult, Deps};
use kas_domain::{AutonomyPolicy, AutonomyState, AutonomyStopReason, ProjectId, TaskId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use time::{Duration, OffsetDateTime};

const BUDGET_THROTTLE: Duration = Duration::seconds(30);

/// Policy, state and budget use for one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutonomySnapshot {
    /// Stored or default policy.
    pub policy: AutonomyPolicy,
    /// Running or stopped state.
    pub state: AutonomyState,
    /// Tokens counted toward the current or last run.
    pub tokens_used: u64,
    /// Whole minutes since the run started.
    pub minutes_used: u32,
}

/// Per-project autonomy mode, stop conditions and resume.
pub struct AutonomyService {
    pub(super) deps: Deps,
    pub(super) repo: Arc<dyn AutonomyRepo>,
    pub(super) feed: Arc<dyn FeedRepo>,
    pub(super) deliverer: Arc<dyn MessageDeliverer>,
    pub(super) failures: Mutex<HashMap<(ProjectId, TaskId), u8>>,
    last_budget: Mutex<HashMap<ProjectId, OffsetDateTime>>,
    baseline: Mutex<HashMap<ProjectId, (OffsetDateTime, u64)>>,
}

impl AutonomyService {
    /// Builds a service over shared deps, stores and coordinator delivery.
    #[must_use]
    pub fn new(
        deps: Deps,
        repo: Arc<dyn AutonomyRepo>,
        feed: Arc<dyn FeedRepo>,
        deliverer: Arc<dyn MessageDeliverer>,
    ) -> Arc<Self> {
        let service = Arc::new(Self {
            deps,
            repo,
            feed,
            deliverer,
            failures: Mutex::new(HashMap::new()),
            last_budget: Mutex::new(HashMap::new()),
            baseline: Mutex::new(HashMap::new()),
        });
        super::listen::spawn(&service);
        service
    }

    /// Policy, state and budget use. Missing rows default to Manual and Running since project create.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn get(&self, project: ProjectId) -> AppResult<AutonomySnapshot> {
        let (policy, state) = self.load(project).await?;
        let (tokens_used, minutes_used) = self.budget_use(project, &state).await?;
        Ok(AutonomySnapshot {
            policy,
            state,
            tokens_used,
            minutes_used,
        })
    }

    /// Replaces the stored policy; run state is unchanged.
    ///
    /// # Errors
    /// Missing project, invalid policy, or storage failures.
    pub async fn set_policy(&self, project: ProjectId, policy: AutonomyPolicy) -> AppResult<()> {
        let (_, state) = self.load(project).await?;
        self.persist(project, &policy, &state).await?;
        self.deps
            .bus
            .publish(crate::AppEvent::AutonomyChanged { project });
        Ok(())
    }

    /// Stops autonomy with [`AutonomyStopReason::UserPaused`].
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn pause(&self, project: ProjectId) -> AppResult<()> {
        self.apply_stop(project, AutonomyStopReason::UserPaused)
            .await?;
        Ok(())
    }

    /// Starts a new run, resetting failure counters and the budget clock.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn resume(&self, project: ProjectId) -> AppResult<()> {
        crate::services::lookup::load_project(&self.deps, project).await?;
        self.apply_resume(project).await
    }

    /// One-line guidance appended to the coordinator report body.
    ///
    /// # Errors
    /// Storage failures while loading the policy.
    pub async fn guidance(&self, project: ProjectId) -> AppResult<&'static str> {
        let (policy, _) = self.load(project).await?;
        Ok(guidance_line(policy.mode()))
    }

    /// `Some(describe)` when autonomy is stopped.
    ///
    /// # Errors
    /// Storage failures while loading state.
    pub async fn stopped_reason(&self, project: ProjectId) -> AppResult<Option<String>> {
        let (_, state) = self.load(project).await?;
        Ok(match state {
            AutonomyState::Stopped { reason, .. } => Some(reason.describe()),
            AutonomyState::Running { .. } => None,
        })
    }

    pub(super) async fn load(
        &self,
        project: ProjectId,
    ) -> AppResult<(AutonomyPolicy, AutonomyState)> {
        let loaded = crate::services::lookup::load_project(&self.deps, project).await?;
        if let Some(row) = self.repo.get(project).await? {
            return Ok(row);
        }
        Ok((
            AutonomyPolicy::new_default(),
            AutonomyState::running(loaded.created_at()),
        ))
    }

    pub(super) fn reset_project(&self, project: ProjectId) {
        lock(&self.failures).retain(|(pid, _), _| *pid != project);
        lock(&self.last_budget).remove(&project);
        lock(&self.baseline).remove(&project);
    }

    pub(super) fn budget_due(&self, project: ProjectId) -> bool {
        let now = self.deps.clock.now();
        match lock(&self.last_budget).get(&project) {
            Some(prev) => now - *prev >= BUDGET_THROTTLE,
            None => true,
        }
    }

    pub(super) fn mark_budget(&self, project: ProjectId) {
        lock(&self.last_budget).insert(project, self.deps.clock.now());
    }

    async fn budget_use(&self, project: ProjectId, state: &AutonomyState) -> AppResult<(u64, u32)> {
        let since = match state {
            AutonomyState::Running { since } => *since,
            AutonomyState::Stopped { .. } => lock(&self.baseline)
                .get(&project)
                .map_or_else(|| self.deps.clock.now(), |(at, _)| *at),
        };
        self.tokens_and_minutes(project, since).await
    }

    pub(super) async fn tokens_and_minutes(
        &self,
        project: ProjectId,
        since: OffsetDateTime,
    ) -> AppResult<(u64, u32)> {
        self.ensure_baseline(project, since).await?;
        let now = self.deps.clock.now();
        let baseline = lock(&self.baseline)
            .get(&project)
            .map_or(0, |(_, tokens)| *tokens);
        let stored = stored_tokens(&self.deps, project).await?;
        let events = event_tokens(&self.deps, project, since).await?;
        let used = stored.saturating_sub(baseline).max(events);
        Ok((used, elapsed_minutes(since, now)))
    }

    async fn ensure_baseline(&self, project: ProjectId, since: OffsetDateTime) -> AppResult<()> {
        let missing = {
            let map = lock(&self.baseline);
            map.get(&project).is_none_or(|(at, _)| *at != since)
        };
        if missing {
            self.snapshot_baseline_at(project, since).await?;
        }
        Ok(())
    }

    pub(super) async fn snapshot_baseline(&self, project: ProjectId) -> AppResult<()> {
        let (_, state) = self.load(project).await?;
        let since = state.since().unwrap_or_else(|| self.deps.clock.now());
        self.snapshot_baseline_at(project, since).await
    }

    async fn snapshot_baseline_at(
        &self,
        project: ProjectId,
        since: OffsetDateTime,
    ) -> AppResult<()> {
        let created = crate::services::lookup::load_project(&self.deps, project)
            .await?
            .created_at();
        let tokens = if since <= created {
            0
        } else {
            stored_tokens(&self.deps, project).await?
        };
        lock(&self.baseline).insert(project, (since, tokens));
        Ok(())
    }
}
