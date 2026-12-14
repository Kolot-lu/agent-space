//! Provider setup commands.

use super::{Handler, failure};
use crate::mapping;
use kas_domain::{ProviderId, SecretValue};
use kas_protocol::{CommandOutput, Outcome};
use std::future::Future;
use std::path::PathBuf;

impl Handler {
    pub(super) async fn provider_statuses(&self) -> Outcome {
        match self.setup.status_all().await {
            Ok(statuses) => Outcome::Success {
                output: CommandOutput::ProviderStatuses {
                    statuses: statuses
                        .iter()
                        .map(mapping::provider_setup_status)
                        .collect(),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn provider_status(&self, provider: String) -> Outcome {
        self.with_provider(provider, |setup, id| async move { setup.status(&id).await })
            .await
    }

    pub(super) async fn provider_use_binary(&self, provider: String, path: String) -> Outcome {
        self.with_provider(provider, move |setup, id| async move {
            setup.use_binary(&id, PathBuf::from(path)).await
        })
        .await
    }

    pub(super) async fn provider_set_api_key(&self, provider: String, key: &str) -> Outcome {
        let secret = match SecretValue::new(key) {
            Ok(secret) => secret,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        self.with_provider(provider, move |setup, id| async move {
            setup.set_api_key(&id, secret).await
        })
        .await
    }

    pub(super) async fn provider_clear_api_key(&self, provider: String) -> Outcome {
        self.with_provider(provider, |setup, id| async move {
            setup.clear_api_key(&id).await
        })
        .await
    }

    pub(super) async fn provider_install(&self, provider: String) -> Outcome {
        self.with_provider(
            provider,
            |setup, id| async move { setup.install(&id).await },
        )
        .await
    }

    pub(super) async fn provider_cancel_install(&self, provider: String) -> Outcome {
        self.with_provider(provider, |setup, id| async move {
            setup.cancel_install(&id).await
        })
        .await
    }

    pub(super) async fn provider_update(&self, provider: String) -> Outcome {
        self.with_provider(provider, |setup, id| async move { setup.update(&id).await })
            .await
    }

    pub(super) async fn provider_remove(&self, provider: String) -> Outcome {
        self.with_provider(provider, |setup, id| async move { setup.remove(&id).await })
            .await
    }

    pub(super) async fn provider_sign_in(&self, provider: String) -> Outcome {
        self.with_provider(
            provider,
            |setup, id| async move { setup.sign_in(&id).await },
        )
        .await
    }

    pub(super) async fn provider_sign_in_reopen(&self, provider: String) -> Outcome {
        self.with_provider(provider, |setup, id| async move {
            setup.reopen_sign_in(&id).await
        })
        .await
    }

    pub(super) async fn provider_sign_in_cancel(&self, provider: String) -> Outcome {
        self.with_provider(provider, |setup, id| async move {
            setup.cancel_sign_in(&id).await
        })
        .await
    }

    pub(super) async fn provider_sign_out(&self, provider: String) -> Outcome {
        self.with_provider(
            provider,
            |setup, id| async move { setup.sign_out(&id).await },
        )
        .await
    }

    pub(super) async fn provider_sign_out_everywhere(&self, provider: String) -> Outcome {
        self.with_provider(provider, |setup, id| async move {
            setup.sign_out_everywhere(&id).await
        })
        .await
    }

    async fn with_provider<F, Fut>(&self, provider: String, run: F) -> Outcome
    where
        F: FnOnce(std::sync::Arc<kas_app::ProviderSetupService>, ProviderId) -> Fut,
        Fut: Future<Output = Result<kas_app::ProviderSetupStatus, kas_app::AppError>>,
    {
        let provider = match ProviderId::new(&provider) {
            Ok(provider) => provider,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        one_status(run(std::sync::Arc::clone(&self.setup), provider).await)
    }
}

fn one_status(result: Result<kas_app::ProviderSetupStatus, kas_app::AppError>) -> Outcome {
    match result {
        Ok(status) => Outcome::Success {
            output: CommandOutput::ProviderStatus {
                status: mapping::provider_setup_status(&status),
            },
        },
        Err(err) => failure(err),
    }
}
