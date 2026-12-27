//! Device profile, load budget and Auto/Manual command limits.

use super::pace::{OtherCpu, PaceInputs, plan_pace};
use super::{IndexPlan, background_gate, derive_budget, derived_limits, detect_profile};
use crate::ports::{
    BackgroundGate, CommandLimits, DeviceProfile, HostFacts, HostProbe, IndexPace, LimitsMode,
    ProfileSource, ResourceBudget, ResourceView, SettingsRepo, StoredResources, SystemLoad,
};
use crate::{AppEvent, AppResult, EventBus};
use std::sync::{Arc, Mutex, MutexGuard};
use time::OffsetDateTime;

/// Owns the device profile, limits mode and the last background-gate decision.
pub struct ResourceGovernor {
    bus: Arc<dyn EventBus>,
    settings: Arc<dyn SettingsRepo>,
    probe: Arc<dyn HostProbe>,
    state: Mutex<Inner>,
}

struct Inner {
    facts: HostFacts,
    profile_override: Option<DeviceProfile>,
    limits_mode: LimitsMode,
    manual_limits: CommandLimits,
    budget: ResourceBudget,
    background: BackgroundGate,
    fast_indexing: bool,
    light_lane: bool,
    index_pace: IndexPace,
    other_cpu: OtherCpu,
    last_load: SystemLoad,
    last_view: ResourceView,
}

impl ResourceGovernor {
    /// Builds a governor from already-loaded stored resources and the manual limits seed.
    #[must_use]
    pub fn new(
        bus: Arc<dyn EventBus>,
        settings: Arc<dyn SettingsRepo>,
        probe: Arc<dyn HostProbe>,
        stored: StoredResources,
        manual_limits: CommandLimits,
    ) -> Self {
        let facts = probe.facts();
        let inner = Inner::from_stored(facts, stored, manual_limits);
        Self {
            bus,
            settings,
            probe,
            state: Mutex::new(inner),
        }
    }

    /// Effective command limits (Auto → derived; Manual → saved).
    #[must_use]
    pub fn limits(&self) -> CommandLimits {
        self.lock().effective_limits()
    }

    /// Current load budget.
    #[must_use]
    pub fn budget(&self) -> ResourceBudget {
        self.lock().budget.clone()
    }

    /// Last background gate decision; never blocks on a sample.
    #[must_use]
    pub fn background(&self) -> BackgroundGate {
        self.lock().background.clone()
    }

    /// Snapshot for protocol, MCP and Doctor.
    #[must_use]
    pub fn view(&self) -> ResourceView {
        self.lock().view()
    }

    /// Validates and persists Manual limits.
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] when thresholds are inconsistent; storage failures.
    pub async fn set_manual_limits(&self, limits: CommandLimits) -> AppResult<()> {
        limits.validate()?;
        self.settings.save_command_limits(&limits).await?;
        self.persist_resources(|inner| {
            inner.manual_limits = limits;
            inner.limits_mode = LimitsMode::Manual;
        })
        .await?;
        Ok(())
    }

    /// Switches to Auto limits, persists and returns the new view.
    ///
    /// # Errors
    /// Storage failures from the settings port.
    pub async fn use_automatic_limits(&self) -> AppResult<ResourceView> {
        self.persist_resources(|inner| {
            inner.limits_mode = LimitsMode::Auto;
        })
        .await
    }

    /// Turns the "index faster when idle and plugged in" setting on or off, persists it and
    /// returns the new view.
    ///
    /// # Errors
    /// Storage failures from the settings port.
    pub async fn set_fast_indexing(&self, enabled: bool) -> AppResult<ResourceView> {
        self.persist_resources(|inner| inner.fast_indexing = enabled)
            .await
    }

    /// Whether a light command may start beside a running heavy one.
    #[must_use]
    pub fn light_lane(&self) -> bool {
        self.lock().light_lane
    }

    /// Turns the light lane on or off, persists it and returns the new view.
    ///
    /// # Errors
    /// Storage failures from the settings port.
    pub async fn set_light_lane(&self, enabled: bool) -> AppResult<ResourceView> {
        self.persist_resources(|inner| inner.light_lane = enabled)
            .await
    }

    /// Decides the pace of the next background-indexing batch and remembers it for the view.
    ///
    /// `busy_agents` is the number of agents with a running turn in any project. While
    /// `may_speed_up` is false a throttled loop stays throttled, which keeps it from flapping
    /// between paces. A change of pace is published as a resources update.
    #[must_use]
    pub fn plan_indexing(&self, busy_agents: u32, may_speed_up: bool) -> IndexPlan {
        let (plan, changed) = {
            let mut inner = self.lock();
            let plan = plan_pace(
                &inner.facts,
                &inner.last_load,
                &PaceInputs {
                    enabled: inner.fast_indexing,
                    other_cpu: inner.other_cpu,
                    busy_agents,
                },
            );
            let plan = if !may_speed_up && inner.index_pace == IndexPace::Throttled {
                IndexPlan {
                    pace: IndexPace::Throttled,
                    fast_threads: None,
                }
            } else {
                plan
            };
            let changed = inner.index_pace != plan.pace;
            inner.index_pace = plan.pace;
            if changed {
                inner.last_view = inner.view();
            }
            (plan, changed)
        };
        if changed {
            self.publish_view();
        }
        plan
    }

    /// Sets a profile override (`None` = detect), persists and returns the new view.
    ///
    /// # Errors
    /// Storage failures from the settings port.
    pub async fn set_profile(&self, profile: Option<DeviceProfile>) -> AppResult<ResourceView> {
        self.persist_resources(|inner| {
            inner.profile_override = profile;
            inner.recompute_budget();
        })
        .await
    }

    async fn persist_resources(&self, mutate: impl FnOnce(&mut Inner)) -> AppResult<ResourceView> {
        let stored = {
            let mut inner = self.lock();
            mutate(&mut inner);
            inner.stored()
        };
        self.settings.save_resources(&stored).await?;
        let view = self.view();
        self.publish_view();
        Ok(view)
    }

    /// Re-probes facts, recomputes the budget and updates the gate with hysteresis.
    ///
    /// Returns `true` when the budget or background gate differs from the last snapshot.
    pub fn on_sample(&self, load: &SystemLoad, running_heavy: u32) -> bool {
        self.on_sample_with_own(load, running_heavy, 0)
    }

    /// Like [`Self::on_sample`], also telling the governor how much of the CPU reading is this
    /// process's own work, so indexing can judge the load of other programs.
    pub fn on_sample_with_own(
        &self,
        load: &SystemLoad,
        running_heavy: u32,
        own_cpu_percent: u8,
    ) -> bool {
        let facts = self.probe.facts();
        let changed = {
            let mut inner = self.lock();
            inner.facts = facts;
            inner.other_cpu.record(load, own_cpu_percent);
            inner.last_load = load.clone();
            inner.recompute_budget();
            let was_paused = matches!(inner.background, BackgroundGate::Paused { .. });
            inner.background =
                background_gate(&inner.budget, &inner.facts, load, running_heavy, was_paused);
            inner.take_changed()
        };
        if changed {
            self.publish_view();
        }
        changed
    }

    fn publish_view(&self) {
        self.bus
            .publish(AppEvent::ResourcesChanged { view: self.view() });
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        crate::services::lock(&self.state)
    }
}

impl Inner {
    fn from_stored(
        facts: HostFacts,
        stored: StoredResources,
        manual_limits: CommandLimits,
    ) -> Self {
        let facts_for_load = facts.clone();
        let budget = budget_for(&facts, stored.profile);
        let background = background_gate(&budget, &facts, &idle_load(&facts), 0, false);
        let limits = match stored.limits_mode {
            LimitsMode::Auto => derived_limits(&budget, &facts),
            LimitsMode::Manual => manual_limits.clone(),
        };
        let auto_limits = derived_limits(&budget, &facts);
        let last_view = ResourceView {
            facts: facts.clone(),
            detected: detect_profile(&facts),
            budget: budget.clone(),
            limits_mode: stored.limits_mode,
            limits,
            auto_limits,
            background: background.clone(),
            fast_indexing: stored.fast_indexing,
            light_lane: stored.light_lane,
            index_pace: IndexPace::Throttled,
        };
        Self {
            facts,
            profile_override: stored.profile,
            limits_mode: stored.limits_mode,
            manual_limits,
            budget,
            background,
            fast_indexing: stored.fast_indexing,
            light_lane: stored.light_lane,
            index_pace: IndexPace::Throttled,
            other_cpu: OtherCpu::default(),
            last_load: idle_load(&facts_for_load),
            last_view,
        }
    }

    fn recompute_budget(&mut self) {
        self.budget = budget_for(&self.facts, self.profile_override);
    }

    fn take_changed(&mut self) -> bool {
        let view = self.view();
        let changed =
            self.last_view.budget != view.budget || self.last_view.background != view.background;
        self.last_view = view;
        changed
    }

    fn effective_limits(&self) -> CommandLimits {
        match self.limits_mode {
            LimitsMode::Auto => derived_limits(&self.budget, &self.facts),
            LimitsMode::Manual => self.manual_limits.clone(),
        }
    }

    fn stored(&self) -> StoredResources {
        StoredResources {
            profile: self.profile_override,
            limits_mode: self.limits_mode,
            fast_indexing: self.fast_indexing,
            light_lane: self.light_lane,
        }
    }

    fn view(&self) -> ResourceView {
        ResourceView {
            facts: self.facts.clone(),
            detected: detect_profile(&self.facts),
            budget: self.budget.clone(),
            limits_mode: self.limits_mode,
            limits: self.effective_limits(),
            auto_limits: derived_limits(&self.budget, &self.facts),
            background: self.background.clone(),
            fast_indexing: self.fast_indexing,
            light_lane: self.light_lane,
            index_pace: self.index_pace,
        }
    }
}

fn budget_for(facts: &HostFacts, profile_override: Option<DeviceProfile>) -> ResourceBudget {
    let detected = detect_profile(facts);
    let (profile, source) = match profile_override {
        Some(profile) => (profile, ProfileSource::User),
        None => (detected, ProfileSource::Detected),
    };
    derive_budget(facts, profile, source)
}

fn idle_load(facts: &HostFacts) -> SystemLoad {
    SystemLoad {
        ram_used_percent: 0,
        ram_total_bytes: facts.ram_total_bytes,
        ram_available_bytes: facts.ram_total_bytes,
        swap_used_percent: 0,
        cpu_percent: 0,
        sampled_at: OffsetDateTime::UNIX_EPOCH,
    }
}
