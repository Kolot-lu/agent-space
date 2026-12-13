//! In-memory [`SettingsRepo`].

use crate::ports::{SettingsRepo, StoredSettings};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{ModelChoice, ModelDefaults, ProjectId, RoleName};
use std::collections::HashMap;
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
}
