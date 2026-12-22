//! Live model discovery: `initialize` + `session/new` only, then stop.

use super::spawn::{SpawnPlan, spawn_provider};
use crate::catalog::parse_models_from_session_new;
use crate::error::{ProviderError, into_app_result};
use crate::registry::ProviderRegistry;
use kas_app::{AppResult, LaunchPrep, LaunchSpec, ModelDiscovery, ModelOption, ProcessEnv};
use kas_domain::{AgentId, ModelChoice, ModelId, PermissionMode, ProviderId};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::time::timeout;
use uuid::Uuid;

/// Default bound for discovery (initialize + session/new).
pub const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(30);

/// ACP-backed [`ModelDiscovery`] using the same launch path as real sessions.
pub struct AcpModelDiscovery {
    registry: ProviderRegistry,
    launch: Arc<dyn LaunchPrep>,
    timeout: Duration,
}

impl AcpModelDiscovery {
    /// Discovers models through `registry`, resolving binaries via `launch`.
    #[must_use]
    pub fn new(registry: ProviderRegistry, launch: Arc<dyn LaunchPrep>) -> Self {
        Self {
            registry,
            launch,
            timeout: DISCOVERY_TIMEOUT,
        }
    }

    /// Overrides the discovery timeout (tests).
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

#[async_trait::async_trait]
impl ModelDiscovery for AcpModelDiscovery {
    async fn discover(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>> {
        into_app_result(self.discover_inner(provider).await)
    }
}

impl AcpModelDiscovery {
    async fn discover_inner(
        &self,
        provider: &ProviderId,
    ) -> Result<Vec<ModelOption>, ProviderError> {
        let temp = discovery_tempdir()?;
        let mut spec = discovery_launch_spec(provider, temp.path().to_path_buf())?;
        self.launch
            .prepare(&mut spec)
            .await
            .map_err(|err| ProviderError::provider(err.to_string()))?;
        let plan = SpawnPlan::from_registry(
            &self.registry,
            provider,
            spec.binary_override.clone(),
            spec.extra_env.clone(),
            spec.cwd.clone(),
        )?;
        let result = discover_with_plan(plan, self.timeout).await;
        drop(temp);
        result
    }
}

fn discovery_tempdir() -> Result<TempDir, ProviderError> {
    tempfile::Builder::new()
        .prefix("kas-models-")
        .tempdir()
        .map_err(|err| ProviderError::runtime(format!("create temp cwd: {err}")))
}

async fn discover_with_plan(
    plan: SpawnPlan,
    bound: Duration,
) -> Result<Vec<ModelOption>, ProviderError> {
    let cwd = plan.cwd.display().to_string();
    let mut spawned = spawn_provider(&plan)?;
    let outcome = timeout(bound, run_discovery_rpc(spawned.stdin, spawned.stdout, cwd)).await;
    let _ = spawned.child.kill().await;
    let _ = spawned.child.wait().await;
    match outcome {
        Ok(Ok(models)) if models.is_empty() => Err(ProviderError::provider(
            "provider returned an empty model list",
        )),
        Ok(Ok(models)) => Ok(models),
        Ok(Err(err)) => Err(err),
        Err(_) => Err(ProviderError::provider(
            "model discovery timed out after 30s",
        )),
    }
}

async fn run_discovery_rpc(
    stdin: tokio::process::ChildStdin,
    stdout: tokio::process::ChildStdout,
    cwd: String,
) -> Result<Vec<ModelOption>, ProviderError> {
    let mut writer = stdin;
    let mut reader = BufReader::new(stdout).lines();
    write_rpc(&mut writer, 1, "initialize", initialize_params()).await?;
    wait_for_result(&mut reader, &mut writer, 1).await?;
    write_rpc(
        &mut writer,
        2,
        "session/new",
        json!({
            "cwd": cwd,
            "mcpServers": []
        }),
    )
    .await?;
    let result = wait_for_result(&mut reader, &mut writer, 2).await?;
    Ok(parse_models_from_session_new(&result)
        .iter()
        .map(crate::catalog::ModelCatalogEntry::to_app_option)
        .collect())
}

async fn write_rpc(
    writer: &mut tokio::process::ChildStdin,
    id: u64,
    method: &str,
    params: Value,
) -> Result<(), ProviderError> {
    let line = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    });
    let mut bytes = serde_json::to_vec(&line)
        .map_err(|err| ProviderError::provider(format!("encode rpc: {err}")))?;
    bytes.push(b'\n');
    writer
        .write_all(&bytes)
        .await
        .map_err(|err| ProviderError::runtime(format!("write rpc: {err}")))?;
    writer
        .flush()
        .await
        .map_err(|err| ProviderError::runtime(format!("flush rpc: {err}")))?;
    Ok(())
}

async fn wait_for_result(
    reader: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    writer: &mut tokio::process::ChildStdin,
    expect_id: u64,
) -> Result<Value, ProviderError> {
    loop {
        let line = reader
            .next_line()
            .await
            .map_err(|err| ProviderError::runtime(format!("read rpc: {err}")))?
            .ok_or_else(|| ProviderError::provider("provider closed stdout during discovery"))?;
        let value: Value = serde_json::from_str(&line)
            .map_err(|err| ProviderError::provider(format!("invalid rpc json: {err}")))?;
        if value.get("method").is_some() {
            if let Some(id) = value.get("id").cloned() {
                // Agent request during discovery — reject so the peer does not hang.
                let reject = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32601, "message": "not supported during model discovery" }
                });
                let mut bytes = serde_json::to_vec(&reject)
                    .map_err(|err| ProviderError::provider(format!("encode reject: {err}")))?;
                bytes.push(b'\n');
                let _ = writer.write_all(&bytes).await;
            }
            continue;
        }
        let Some(id) = value.get("id").and_then(Value::as_u64) else {
            continue;
        };
        if id != expect_id {
            continue;
        }
        if let Some(error) = value.get("error") {
            return Err(ProviderError::provider(format!(
                "discovery rpc error: {error}"
            )));
        }
        return value
            .get("result")
            .cloned()
            .ok_or_else(|| ProviderError::provider("discovery response missing result"));
    }
}

fn discovery_launch_spec(provider: &ProviderId, cwd: PathBuf) -> Result<LaunchSpec, ProviderError> {
    let model = ModelId::new("discovery")
        .map_err(|err| ProviderError::provider(format!("invalid discovery model id: {err}")))?;
    Ok(LaunchSpec {
        agent_id: AgentId::from_uuid(Uuid::nil()),
        model: ModelChoice {
            provider: provider.clone(),
            model,
            reasoning_effort: None,
        },
        permission_mode: PermissionMode::Manual,
        cwd,
        resume_session: None,
        mcp: None,
        binary_override: None,
        extra_env: ProcessEnv::new(),
        extra_mcp: Vec::new(),
        extra_dirs: Vec::new(),
    })
}

/// `initialize` params for discovery; advertises `session.compaction` like a real session.
fn initialize_params() -> Value {
    json!({
        "protocolVersion": 1,
        "clientCapabilities": {
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
            "session": { "compaction": {} }
        },
        "clientInfo": {
            "name": "kas",
            "title": "Kolot Agent Space",
            "version": "0.0.0"
        }
    })
}

#[cfg(test)]
mod tests {
    use super::initialize_params;

    #[test]
    fn discovery_initialize_advertises_session_compaction() {
        let params = initialize_params();
        assert_eq!(
            params["clientCapabilities"]["session"]["compaction"],
            serde_json::json!({})
        );
    }
}
