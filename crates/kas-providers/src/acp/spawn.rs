//! Shared provider process spawn for ACP sessions and model discovery (through the injected spawner).

use crate::cli::{Caller, log_start};
use crate::error::{ProviderError, ProviderResult};
use crate::limits::LimitDialect;
use crate::profile::ProviderProfile;
use crate::registry::ProviderRegistry;
use kas_app::{LaunchSpec, PipedProcess, ProcessEnv, ProcessSpawner, ProcessSpec};
use kas_domain::ProviderId;
use std::path::PathBuf;
use std::sync::Arc;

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
        let mut args = Vec::new();
        if profile.capabilities().trusts_workspace() {
            // Global options come before the subcommand; only the session folder is trusted.
            args.extend(["--trust".to_owned(), "--workspace".to_owned()]);
            args.push(cwd.to_string_lossy().into_owned());
        }
        args.extend(profile.args().iter().cloned());
        Self {
            binary,
            args,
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

/// Spawns the provider process for `plan` with a stdin pipe; stderr is drained and dropped.
pub(super) async fn spawn_provider(
    spawner: &dyn ProcessSpawner,
    plan: &SpawnPlan,
    provider: &ProviderId,
    caller: Caller,
) -> ProviderResult<Arc<dyn PipedProcess>> {
    log_start(provider, caller, &plan.binary, &plan.args);
    let spec = ProcessSpec::new(&plan.binary, &plan.cwd)
        .args(plan.args.iter().cloned())
        .env(plan.env.iter().cloned())
        .env(plan.extra_env.iter())
        .piped_stdin();
    spawner
        .spawn(spec)
        .await
        .map_err(|err| ProviderError::runtime(format!("spawn provider process: {err}")))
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

    fn launch_in(registry: &ProviderRegistry, provider: &str, cwd: &str) -> SpawnPlan {
        let mut spec = test_launch_spec(provider, PermissionMode::Manual);
        spec.cwd = PathBuf::from(cwd);
        SpawnPlan::from_launch(registry, &spec).expect("plan").0
    }

    #[test]
    fn cursor_trusts_the_session_folder_before_the_subcommand() {
        let registry = ProviderRegistry::with_cursor().expect("cursor");
        for cwd in ["/work/tree-a", "/work/tree b/with space"] {
            let plan = launch_in(&registry, "cursor", cwd);
            assert_eq!(plan.args, ["--trust", "--workspace", cwd, "acp"]);
            assert_eq!(plan.cwd, PathBuf::from(cwd));
        }
    }

    #[test]
    fn extra_and_read_folders_are_never_trusted() {
        let registry = ProviderRegistry::with_cursor().expect("cursor");
        let mut spec = test_launch_spec("cursor", PermissionMode::Manual);
        spec.cwd = PathBuf::from("/work/tree");
        spec.extra_dirs = vec![PathBuf::from("/work/other")];
        spec.read_dirs = vec![PathBuf::from("/work/read")];
        let (plan, _, _) = SpawnPlan::from_launch(&registry, &spec).expect("plan");
        assert_eq!(plan.args, ["--trust", "--workspace", "/work/tree", "acp"]);
    }

    #[test]
    fn other_providers_keep_their_plain_arguments() {
        let registry = ProviderRegistry::with_builtins().expect("builtins");
        for provider in ["claude", "opencode"] {
            let plan = launch_in(&registry, provider, "/work/tree");
            assert!(!plan.args.iter().any(|arg| arg.starts_with("--trust")));
            assert!(!plan.args.contains(&"/work/tree".to_owned()));
        }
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
            plan.extra_env
                .get("OPENCODE_CONFIG_CONTENT")
                .map(|content| content.starts_with(r#"{"permission":{"*":"ask","read":"#)),
            Some(true)
        );
    }
}
