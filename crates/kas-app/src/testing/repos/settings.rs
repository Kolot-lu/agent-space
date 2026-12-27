//! In-memory [`SettingsRepo`].

use crate::ports::{
    CommandLimits, LimitsMode, SessionPolicy, SettingsRepo, StoredResources, StoredSettings,
};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{ModelChoice, ModelDefaults, ProjectId, ProviderId, RoleName};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// In-memory [`SettingsRepo`].
#[derive(Default)]
pub struct FakeSettingsRepo {
    state: Mutex<SettingsTables>,
    fail_writes: AtomicBool,
}

#[derive(Default)]
struct SettingsTables {
    global: Option<ModelDefaults>,
    projects: HashMap<ProjectId, ModelDefaults>,
    roles: HashMap<(ProjectId, RoleName), ModelChoice>,
    last_used: HashMap<ProjectId, ModelChoice>,
    provider_binaries: HashMap<ProviderId, PathBuf>,
    command_limits: Option<CommandLimits>,
    resources: Option<StoredResources>,
    backup_keep_daily: Option<u32>,
    build_budget: Option<u64>,
    session_policy: Option<SessionPolicy>,
}

impl FakeSettingsRepo {
    /// Empty settings store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// When `true`, every write returns [`AppError::Storage`].
    pub fn set_fail_writes(&self, fail: bool) {
        self.fail_writes.store(fail, Ordering::SeqCst);
    }

    fn fail_if_needed(&self) -> AppResult<()> {
        if self.fail_writes.load(Ordering::SeqCst) {
            return Err(AppError::Storage("forced write failure".into()));
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl SettingsRepo for FakeSettingsRepo {
    async fn load(&self) -> AppResult<StoredSettings> {
        let state = lock(&self.state);
        Ok(StoredSettings {
            global: state.global.clone(),
            projects: state
                .projects
                .iter()
                .map(|(id, defaults)| (*id, defaults.clone()))
                .collect(),
            roles: state
                .roles
                .iter()
                .map(|((id, role), choice)| (*id, role.clone(), choice.clone()))
                .collect(),
            last_used: state
                .last_used
                .iter()
                .map(|(id, choice)| (*id, choice.clone()))
                .collect(),
            provider_binaries: state
                .provider_binaries
                .iter()
                .map(|(id, path)| (id.clone(), path.clone()))
                .collect(),
        })
    }

    async fn save_global(&self, defaults: &ModelDefaults) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state).global = Some(defaults.clone());
        Ok(())
    }

    async fn save_project(
        &self,
        project: ProjectId,
        defaults: Option<&ModelDefaults>,
    ) -> AppResult<()> {
        self.fail_if_needed()?;
        let mut state = lock(&self.state);
        match defaults {
            Some(value) => {
                state.projects.insert(project, value.clone());
            }
            None => {
                state.projects.remove(&project);
            }
        }
        Ok(())
    }

    async fn save_role(
        &self,
        project: ProjectId,
        role: &RoleName,
        choice: Option<&ModelChoice>,
    ) -> AppResult<()> {
        self.fail_if_needed()?;
        let mut state = lock(&self.state);
        let key = (project, role.clone());
        match choice {
            Some(value) => {
                state.roles.insert(key, value.clone());
            }
            None => {
                state.roles.remove(&key);
            }
        }
        Ok(())
    }

    async fn save_last_used(&self, project: ProjectId, choice: &ModelChoice) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state).last_used.insert(project, choice.clone());
        Ok(())
    }

    async fn provider_binary(&self, provider: &ProviderId) -> AppResult<Option<PathBuf>> {
        Ok(lock(&self.state).provider_binaries.get(provider).cloned())
    }

    async fn save_provider_binary(&self, provider: &ProviderId, path: &Path) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state)
            .provider_binaries
            .insert(provider.clone(), path.to_path_buf());
        Ok(())
    }

    async fn clear_provider_binary(&self, provider: &ProviderId) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state).provider_binaries.remove(provider);
        Ok(())
    }

    async fn load_command_limits(&self) -> AppResult<Option<CommandLimits>> {
        Ok(lock(&self.state).command_limits.clone())
    }

    async fn save_command_limits(&self, limits: &CommandLimits) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state).command_limits = Some(limits.clone());
        Ok(())
    }

    async fn load_resources(&self) -> AppResult<StoredResources> {
        let state = lock(&self.state);
        if let Some(stored) = &state.resources {
            return Ok(*stored);
        }
        if state.command_limits.is_some() {
            return Ok(StoredResources {
                profile: None,
                limits_mode: LimitsMode::Manual,
                fast_indexing: true,
                light_lane: true,
            });
        }
        Ok(StoredResources {
            profile: None,
            limits_mode: LimitsMode::Auto,
            fast_indexing: true,
            light_lane: true,
        })
    }

    async fn save_resources(&self, resources: &StoredResources) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state).resources = Some(*resources);
        Ok(())
    }

    async fn load_build_budget(&self) -> AppResult<Option<u64>> {
        Ok(lock(&self.state).build_budget)
    }

    async fn save_build_budget(&self, bytes: Option<u64>) -> AppResult<()> {
        lock(&self.state).build_budget = bytes;
        Ok(())
    }

    async fn load_backup_keep_daily(&self) -> AppResult<Option<u32>> {
        Ok(lock(&self.state).backup_keep_daily)
    }

    async fn save_backup_keep_daily(&self, keep: u32) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state).backup_keep_daily = Some(keep);
        Ok(())
    }

    async fn load_session_policy(&self) -> AppResult<Option<SessionPolicy>> {
        Ok(lock(&self.state).session_policy)
    }

    async fn save_session_policy(&self, policy: &SessionPolicy) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state).session_policy = Some(*policy);
        Ok(())
    }
}
