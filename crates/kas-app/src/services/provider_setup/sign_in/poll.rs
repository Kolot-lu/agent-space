//! Background poll until subscription login appears or sign-in times out / is cancelled.

use super::super::classify;
use super::super::install::ActiveInstall;
use crate::AppResult;
use crate::ports::{
    CancelFlag, ProviderSetup, ProviderSetupState, ProviderSetupStatus, SecretStore, SettingsRepo,
    SetupProblem,
};
use kas_domain::{ProviderId, SecretKey};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) struct SignInPollTask {
    pub(super) provider: ProviderId,
    pub(super) cancel: CancelFlag,
    pub(super) previous: ProviderSetupStatus,
    pub(super) poll: Duration,
    pub(super) timeout: Duration,
    pub(super) setup: Arc<dyn ProviderSetup>,
    pub(super) secrets: Arc<dyn SecretStore>,
    pub(super) settings: Arc<dyn SettingsRepo>,
    pub(super) bus: Arc<dyn crate::events::EventBus>,
    pub(super) installs: Arc<Mutex<HashMap<String, ActiveInstall>>>,
    pub(super) last_problems: Arc<Mutex<HashMap<String, SetupProblem>>>,
    pub(super) providers_root: PathBuf,
}

impl SignInPollTask {
    pub(super) async fn run(self) {
        let started = Instant::now();
        loop {
            if self.cancel.is_cancelled() {
                self.finish_cancelled();
                return;
            }
            if started.elapsed() >= self.timeout {
                self.cancel.cancel();
                self.finish_timeout();
                return;
            }
            match self.probe_ready().await {
                Ok(true) => {
                    if let Ok(status) = self.assemble_now().await {
                        self.finish_ok(status);
                        return;
                    }
                }
                Ok(false) => {}
                Err(err) => {
                    self.cancel.cancel();
                    self.finish_failed(err.to_string());
                    return;
                }
            }
            tokio::time::sleep(self.poll).await;
        }
    }

    async fn probe_ready(&self) -> AppResult<bool> {
        let status = self.assemble_now().await?;
        Ok(status.state == ProviderSetupState::Ready)
    }

    async fn assemble_now(&self) -> AppResult<ProviderSetupStatus> {
        let observed = self.setup.status(&self.provider).await?;
        let chosen = self.settings.provider_binary(&self.provider).await?;
        let has_api_key = self
            .secrets
            .get(&SecretKey::provider_api_key(&self.provider))?
            .is_some();
        Ok(classify::classify_setup(
            self.provider.clone(),
            &observed,
            chosen.as_deref(),
            has_api_key,
            &self.providers_root,
        ))
    }

    fn finish_ok(&self, status: ProviderSetupStatus) {
        self.clear_slot();
        self.last_problems
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(self.provider.as_str());
        self.bus
            .publish(crate::events::AppEvent::ProviderStateChanged { status });
    }

    fn finish_cancelled(&self) {
        let previous = self.take_previous();
        self.bus
            .publish(crate::events::AppEvent::ProviderStateChanged { status: previous });
    }

    fn finish_timeout(&self) {
        self.finish_failed("sign-in timed out".into());
    }

    fn finish_failed(&self, message: String) {
        let mut status = self.take_previous();
        let problem = SetupProblem {
            message,
            fix_command: None,
        };
        status.state = ProviderSetupState::Problem;
        status.problem = Some(problem.clone());
        status.sign_in = None;
        status.install = None;
        self.last_problems
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(self.provider.as_str().to_owned(), problem);
        self.bus
            .publish(crate::events::AppEvent::ProviderStateChanged { status });
    }

    fn take_previous(&self) -> ProviderSetupStatus {
        self.installs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(self.provider.as_str())
            .map_or_else(|| self.previous.clone(), |slot| slot.previous)
    }

    fn clear_slot(&self) {
        self.installs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(self.provider.as_str());
    }
}
