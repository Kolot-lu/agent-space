//! One-shot account-usage read: `initialize` + `quota/status` only, then stop.

use super::discover::{initialize_params, prepare_plan, wait_for_result, write_rpc};
use super::quota::{QUOTA_REQUEST_TIMEOUT, map_snapshot};
use super::spawn::spawn_provider;
use crate::cli::Caller;
use crate::error::{ProviderError, into_app_result};
use crate::registry::ProviderRegistry;
use agent_client_protocol::v1::schema::QuotaStatusResponse;
use kas_app::{AccountUsageProbe, AppResult, LaunchPrep, PipedProcess};
use kas_domain::{AccountUsage, ProviderId};
use serde_json::{Value, json};
use std::sync::Arc;
use time::OffsetDateTime;
use tokio::time::timeout;

/// ACP-backed [`AccountUsageProbe`] using the same launch path as real sessions.
pub struct AcpAccountUsageProbe {
    registry: ProviderRegistry,
    launch: Arc<dyn LaunchPrep>,
}

impl AcpAccountUsageProbe {
    /// Reads usage through `registry`, resolving binaries via `launch`.
    #[must_use]
    pub fn new(registry: ProviderRegistry, launch: Arc<dyn LaunchPrep>) -> Self {
        Self { registry, launch }
    }

    async fn read_inner(
        &self,
        provider: &ProviderId,
    ) -> Result<Option<AccountUsage>, ProviderError> {
        let (temp, plan) = prepare_plan(&self.registry, self.launch.as_ref(), provider).await?;
        let spawner = self.registry.spawner();
        let process = spawn_provider(spawner.as_ref(), &plan, provider, Caller::Usage).await?;
        let outcome = timeout(QUOTA_REQUEST_TIMEOUT, read_quota(process.as_ref())).await;
        super::session::stop_process(process.as_ref()).await;
        drop(temp);
        let pools = match outcome {
            Ok(result) => result?,
            Err(_) => return Err(ProviderError::provider("quota/status timed out")),
        };
        Ok(map_snapshot(
            provider.clone(),
            &pools,
            OffsetDateTime::now_utc(),
        ))
    }
}

#[async_trait::async_trait]
impl AccountUsageProbe for AcpAccountUsageProbe {
    async fn read(&self, provider: &ProviderId) -> AppResult<Option<AccountUsage>> {
        into_app_result(self.read_inner(provider).await)
    }
}

async fn read_quota(
    process: &dyn PipedProcess,
) -> Result<Vec<agent_client_protocol::v1::schema::QuotaPool>, ProviderError> {
    write_rpc(process, 1, "initialize", initialize_params()).await?;
    let init = wait_for_result(process, 1).await?;
    let supported = init
        .pointer("/agentCapabilities/quota")
        .is_some_and(|quota| !quota.is_null());
    if !supported {
        return Ok(Vec::new());
    }
    write_rpc(process, 2, "quota/status", json!({})).await?;
    let result: Value = wait_for_result(process, 2).await?;
    let response: QuotaStatusResponse = serde_json::from_value(result)
        .map_err(|err| ProviderError::provider(format!("invalid quota/status result: {err}")))?;
    Ok(response.pools)
}
