//! Default auth / URL opener stubs used until [`super::ProviderSetupService::with_auth`].

use crate::ports::{CancelFlag, ProviderAuth, SignInStart, UrlOpener};
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use std::path::Path;

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct UnconfiguredProviderAuth;

#[async_trait::async_trait]
impl ProviderAuth for UnconfiguredProviderAuth {
    async fn start_sign_in(
        &self,
        _provider: &ProviderId,
        _binary: &Path,
        _cancel: CancelFlag,
    ) -> AppResult<SignInStart> {
        Err(AppError::Validation(
            "provider sign-in is not configured".into(),
        ))
    }

    async fn sign_out_everywhere(&self, _provider: &ProviderId, _binary: &Path) -> AppResult<()> {
        Err(AppError::Validation(
            "provider sign-out everywhere is not configured".into(),
        ))
    }

    fn allows_sign_in_url(&self, _provider: &ProviderId, _url: &str) -> bool {
        false
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct NoopUrlOpener;

impl UrlOpener for NoopUrlOpener {
    fn open(&self, _url: &str) -> AppResult<()> {
        Ok(())
    }
}
