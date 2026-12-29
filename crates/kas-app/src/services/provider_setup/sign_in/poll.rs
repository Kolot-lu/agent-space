//! Background poll until subscription login appears or sign-in times out / is cancelled.

use super::super::busy_job::BusyJobPorts;
use super::super::classify;
use crate::AppResult;
use crate::ports::{ProviderSetupState, SetupFix};
use kas_domain::SecretKey;
use std::time::{Duration, Instant};

pub(super) struct SignInPollTask {
    pub(super) ports: BusyJobPorts,
    pub(super) previous: crate::ports::ProviderSetupStatus,
    pub(super) poll: Duration,
    pub(super) timeout: Duration,
}

impl SignInPollTask {
    pub(super) async fn run(self) {
        let started = Instant::now();
        loop {
            if self.ports.cancel.is_cancelled() {
                self.finish_cancelled();
                return;
            }
            if started.elapsed() >= self.timeout {
                self.ports.cancel.cancel();
                self.finish_timeout();
                return;
            }
            match self.probe_ready().await {
                Ok(true) => {
                    if let Ok(status) = self.assemble_now().await {
                        self.ports.finish_ok(status);
                        return;
                    }
                }
                Ok(false) => {}
                Err(err) => {
                    self.ports.cancel.cancel();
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

    async fn assemble_now(&self) -> AppResult<crate::ports::ProviderSetupStatus> {
        let observed = self.ports.shared.setup.status(&self.ports.provider).await?;
        let chosen = self
            .ports
            .shared
            .settings
            .provider_binary(&self.ports.provider)
            .await?;
        let api_key = self
            .ports
            .shared
            .secrets
            .contains(&SecretKey::provider_api_key(&self.ports.provider));
        Ok(classify::classify_setup(
            self.ports.provider.clone(),
            &observed,
            chosen.as_deref(),
            api_key,
            &self.ports.shared.providers_root,
            self.ports.shared.setup.lacks_adapter(&self.ports.provider),
        ))
    }

    fn finish_cancelled(&self) {
        let previous = self
            .ports
            .take_previous()
            .unwrap_or_else(|| self.previous.clone());
        self.ports.publish_restored(previous);
    }

    fn finish_timeout(&self) {
        self.finish_failed("sign-in timed out".into());
    }

    fn finish_failed(&self, message: String) {
        let status = self
            .ports
            .take_previous()
            .unwrap_or_else(|| self.previous.clone());
        self.ports.finish_problem(status, message, SetupFix::SignIn);
    }
}
