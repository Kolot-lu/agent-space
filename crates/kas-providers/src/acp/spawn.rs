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
    ///
    /// Rejects permission modes the profile does not advertise, then merges
    /// [`ProviderProfile::permission_launch_env`] into `extra_env`.
    pub(super) fn from_launch(
        registry: &ProviderRegistry,
        spec: &LaunchSpec,
    ) -> ProviderResult<(Self, String, LimitDialect)> {
        let profile = registry.get(&spec.model.provider)?;
        if !profile.supports_permission_mode(spec.permission_mode) {
            let supported = profile.capabilities().permission_modes().map_or_else(
                || "Manual, AcceptEdits, Auto".to_owned(),
                |modes| {
                    modes
                        .iter()
                        .map(|mode| format!("{mode:?}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                },
            );
            return Err(ProviderError::provider(format!(
                "provider `{}` does not support permission mode {:?}; supported: [{supported}]",
                profile.provider(),
                spec.permission_mode
            )));
        }
        let provider_name = profile.provider().as_str().to_owned();
        let dialect = profile.capabilities().limit_dialect();
        let mut extra_env = spec.extra_env.clone();
        for (key, value) in profile.permission_launch_env(spec.permission_mode) {
            extra_env.insert(key, value);
        }
        let plan = Self::from_profile(
            profile,
            spec.binary_override.clone(),
            extra_env,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::ProviderCapabilities;
    use crate::setup::launch::test_launch_spec;
    use kas_domain::PermissionMode;

    #[test]
    fn rejects_unsupported_permission_mode() {
        const AUTO_ONLY: &[PermissionMode] = &[PermissionMode::Auto];
        let mut registry = ProviderRegistry::new();
        let profile = ProviderProfile::new(
            ProviderId::new("restricted").expect("id"),
            PathBuf::from("bin"),
            Vec::new(),
            std::collections::BTreeMap::new(),
        )
        .with_capabilities(ProviderCapabilities::none().with_permission_modes(Some(AUTO_ONLY)));
        registry.insert(profile);
        let result = SpawnPlan::from_launch(
            &registry,
            &test_launch_spec("restricted", PermissionMode::Manual),
        );
        let Err(err) = result else {
            panic!("must reject unsupported permission mode");
        };
        let message = err.to_string();
        assert!(
            message.contains("does not support permission mode") && message.contains("Manual"),
            "{message}"
        );
    }

    #[test]
    fn opencode_injects_permission_env_on_launch() {
        let registry = ProviderRegistry::with_opencode().expect("opencode");
        let (plan, name, _) = SpawnPlan::from_launch(
            &registry,
            &test_launch_spec("opencode", PermissionMode::Manual),
        )
        .expect("plan");
        assert_eq!(name, "opencode");
        assert_eq!(
            plan.extra_env.get("OPENCODE_CONFIG_CONTENT"),
            Some(r#"{"permission":{"*":"ask"}}"#)
        );
    }
}
