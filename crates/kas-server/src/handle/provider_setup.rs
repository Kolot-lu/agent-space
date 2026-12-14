//! Provider setup commands.

use super::{Handler, failure};
use crate::mapping;
use kas_domain::{ProviderId, SecretValue};
use kas_protocol::{CommandOutput, Outcome};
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
        let provider = match parse_provider(&provider) {
            Ok(provider) => provider,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        one_status(self.setup.status(&provider).await)
    }

    pub(super) async fn provider_use_binary(&self, provider: String, path: String) -> Outcome {
        let provider = match parse_provider(&provider) {
            Ok(provider) => provider,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        one_status(self.setup.use_binary(&provider, PathBuf::from(path)).await)
    }

    pub(super) async fn provider_set_api_key(&self, provider: String, key: &str) -> Outcome {
        let provider = match parse_provider(&provider) {
            Ok(provider) => provider,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        let secret = match SecretValue::new(key) {
            Ok(secret) => secret,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        one_status(self.setup.set_api_key(&provider, secret).await)
    }

    pub(super) async fn provider_clear_api_key(&self, provider: String) -> Outcome {
        let provider = match parse_provider(&provider) {
            Ok(provider) => provider,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        one_status(self.setup.clear_api_key(&provider).await)
    }

    pub(super) async fn provider_install(&self, provider: String) -> Outcome {
        let provider = match parse_provider(&provider) {
            Ok(provider) => provider,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        one_status(self.setup.install(&provider).await)
    }

    pub(super) async fn provider_cancel_install(&self, provider: String) -> Outcome {
        let provider = match parse_provider(&provider) {
            Ok(provider) => provider,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        one_status(self.setup.cancel_install(&provider).await)
    }

    pub(super) async fn provider_update(&self, provider: String) -> Outcome {
        let provider = match parse_provider(&provider) {
            Ok(provider) => provider,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        one_status(self.setup.update(&provider).await)
    }

    pub(super) async fn provider_remove(&self, provider: String) -> Outcome {
        let provider = match parse_provider(&provider) {
            Ok(provider) => provider,
            Err(err) => return failure(kas_app::AppError::Domain(err)),
        };
        one_status(self.setup.remove(&provider).await)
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

fn parse_provider(provider: &str) -> Result<ProviderId, kas_domain::DomainError> {
    ProviderId::new(provider)
}
