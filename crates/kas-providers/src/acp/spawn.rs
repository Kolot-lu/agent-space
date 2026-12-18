//! Shared provider process spawn for ACP sessions and model discovery.

use crate::error::{ProviderError, ProviderResult};
use crate::limits::LimitDialect;
use crate::profile::ProviderProfile;
use crate::registry::ProviderRegistry;
use kas_app::{LaunchSpec, ProcessEnv};
use kas_domain::ProviderId;
use std::path::PathBuf;
use std::process::Stdio as StdStdio;
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

/// Resolved binary and environment for launching a provider profile.
pub(super) struct SpawnPlan {
    pub(super) binary: PathBuf,
    pub(super) args: Vec<String>,
    pub(super) env: Vec<(String, String)>,
    pub(super) extra_env: ProcessEnv,
    pub(super) cwd: PathBuf,
}

impl SpawnPlan {
    /// Builds a plan from the registry profile and an optional launch override.
    pub(super) fn from_registry(
        registry: &ProviderRegistry,
        provider: &ProviderId,
        binary_override: Option<PathBuf>,
        extra_env: ProcessEnv,
        cwd: PathBuf,
    ) -> ProviderResult<Self> {
        let profile = registry.get(provider)?;
        Ok(Self::from_profile(profile, binary_override, extra_env, cwd))
    }

    /// Builds a plan from a launch spec (session start).
    pub(super) fn from_launch(
        registry: &ProviderRegistry,
        spec: &LaunchSpec,
    ) -> ProviderResult<(Self, String, LimitDialect)> {
        let profile = registry.get(&spec.model.provider)?;
        let provider_name = profile.provider().as_str().to_owned();
        let dialect = profile.capabilities().limit_dialect();
        let plan = Self::from_profile(
            profile,
            spec.binary_override.clone(),
            spec.extra_env.clone(),
            spec.cwd.clone(),
        );
        Ok((plan, provider_name, dialect))
    }

    fn from_profile(
        profile: &ProviderProfile,
        binary_override: Option<PathBuf>,
        extra_env: ProcessEnv,
        cwd: PathBuf,
    ) -> Self {
        let binary = binary_override.unwrap_or_else(|| profile.binary().clone());
        Self {
            binary,
            args: profile.args().to_vec(),
            env: profile
                .env()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            extra_env,
            cwd,
        }
    }
}

/// Spawned provider child with stdio pipes taken for ACP.
pub(super) struct SpawnedProvider {
    pub(super) child: Child,
    pub(super) stdin: ChildStdin,
    pub(super) stdout: ChildStdout,
}

/// Spawns the provider process for `plan`.
pub(super) fn spawn_provider(plan: &SpawnPlan) -> ProviderResult<SpawnedProvider> {
    let mut command = Command::new(&plan.binary);
    command
        .args(&plan.args)
        .envs(plan.env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .envs(plan.extra_env.iter())
        .current_dir(&plan.cwd)
        .stdin(StdStdio::piped())
        .stdout(StdStdio::piped())
        .stderr(StdStdio::piped())
        .kill_on_drop(true);
    let mut child = command
        .spawn()
        .map_err(|err| ProviderError::runtime(format!("spawn provider process: {err}")))?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| ProviderError::runtime("provider stdin pipe missing"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ProviderError::runtime("provider stdout pipe missing"))?;
    if let Some(stderr) = child.stderr.take() {
        tokio::spawn(async move {
            use tokio::io::{AsyncBufReadExt, BufReader};
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(_line)) = lines.next_line().await {}
        });
    }
    Ok(SpawnedProvider {
        child,
        stdin,
        stdout,
    })
}
