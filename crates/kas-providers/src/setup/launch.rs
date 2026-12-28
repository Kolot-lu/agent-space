//! Injects the resolved CLI path and API key into a [`LaunchSpec`](kas_app::LaunchSpec).

use super::detect::{SearchRoots, preferred_install};
use super::resolve::resolve_chosen_or_existing;
use crate::profile::LaunchEnvKind;
use crate::profiles::{AdapterLookup, resolve_env_override, setup_spec_for};
use kas_app::{AppResult, LaunchPrep, LaunchSpec, SecretStore, SettingsRepo};
use kas_domain::{ProviderId, SecretKey, SecretValue};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Reads the stored binary and keychain, then fills `binary_override` and `extra_env`.
pub struct ProviderLaunchPrep {
    settings: Arc<dyn SettingsRepo>,
    secrets: Arc<dyn SecretStore>,
    roots: SearchRoots,
    adapter: AdapterLookup,
}

impl ProviderLaunchPrep {
    /// Prep used by the daemon before every provider spawn.
    #[must_use]
    pub fn new(
        settings: Arc<dyn SettingsRepo>,
        secrets: Arc<dyn SecretStore>,
        roots: SearchRoots,
    ) -> Self {
        Self {
            settings,
            secrets,
            roots,
            adapter: AdapterLookup::default(),
        }
    }

    /// Where KAS keeps its own downloads, so a launch can use the adapter found there.
    #[must_use]
    pub fn with_providers_root(mut self, providers_root: PathBuf) -> Self {
        self.adapter = self.adapter.in_root(providers_root);
        self
    }
}

#[async_trait::async_trait]
impl LaunchPrep for ProviderLaunchPrep {
    async fn prepare(&self, spec: &mut LaunchSpec) -> AppResult<()> {
        let provider = spec.model.provider.clone();
        let chosen = self.settings.provider_binary(&provider).await?;
        let existing = existing_cli(&provider, &self.roots);
        let cli = resolve_chosen_or_existing(chosen.as_deref(), existing);
        let secret = self.secrets.get(&SecretKey::provider_api_key(&provider))?;
        apply_provider_env(&provider, cli.as_deref(), secret.as_ref(), spec);
        if setup_spec_for(provider.as_str()).is_some_and(|setup| setup.kas_adapter)
            && let Some(adapter) = self.adapter.kas_copy()
        {
            spec.binary_override = Some(adapter);
        }
        Ok(())
    }
}

fn existing_cli(provider: &ProviderId, roots: &SearchRoots) -> Option<PathBuf> {
    if let Some(spec) = setup_spec_for(provider.as_str())
        && let Some(env_name) = spec.path_override_env
        && let Some(path) = resolve_env_override(env_name)
    {
        return Some(path);
    }
    preferred_install(provider, roots).map(|(path, _)| path)
}

fn apply_provider_env(
    provider: &ProviderId,
    cli: Option<&Path>,
    secret: Option<&SecretValue>,
    spec: &mut LaunchSpec,
) {
    let Some(setup) = setup_spec_for(provider.as_str()) else {
        return;
    };
    match setup.launch {
        LaunchEnvKind::CliPathEnv {
            cli_path_env,
            api_key_env,
        } => {
            if let Some(path) = cli {
                spec.extra_env
                    .insert(cli_path_env, path.display().to_string());
            }
            insert_api_key(spec, api_key_env, secret);
        }
        LaunchEnvKind::BinaryOverride { api_key_env } => {
            if let Some(path) = cli {
                spec.binary_override = Some(path.to_path_buf());
            }
            insert_api_key(spec, api_key_env, secret);
        }
    }
}

fn insert_api_key(spec: &mut LaunchSpec, api_key_env: Option<&str>, secret: Option<&SecretValue>) {
    if let (Some(env_name), Some(value)) = (api_key_env, secret) {
        spec.extra_env.insert(env_name, value.expose());
    }
}

/// Minimal [`LaunchSpec`] for unit tests (shared so spawn/launch don't duplicate the struct literal).
#[cfg(test)]
pub(crate) fn test_launch_spec(
    provider: &str,
    permission_mode: kas_domain::PermissionMode,
) -> LaunchSpec {
    use kas_domain::{AgentId, ModelChoice, ModelId};
    use uuid::Uuid;
    LaunchSpec::new(
        AgentId::from_uuid(Uuid::from_u128(1)),
        ModelChoice {
            provider: ProviderId::new(provider).expect("provider"),
            model: ModelId::new("model").expect("model"),
            reasoning_effort: None,
        },
        permission_mode,
        std::env::temp_dir(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::adapter_file_name;
    use kas_app::LaunchSpec;
    use kas_app::testing::{FakeSettingsRepo, InMemorySecretStore};
    use kas_domain::{PermissionMode, SecretValue};
    use std::fs;

    fn spec_for(provider: &str) -> LaunchSpec {
        test_launch_spec(provider, PermissionMode::Manual)
    }

    async fn prep_with_binary(
        provider: &str,
        cli_name: &str,
    ) -> (tempfile::TempDir, PathBuf, ProviderLaunchPrep) {
        let root = tempfile::tempdir().expect("temp");
        let cli = root.path().join(cli_name);
        fs::write(&cli, b"bin").expect("cli");
        let settings = Arc::new(FakeSettingsRepo::new());
        let secrets = Arc::new(InMemorySecretStore::new());
        let provider_id = ProviderId::new(provider).expect("provider");
        settings
            .save_provider_binary(&provider_id, &cli)
            .await
            .expect("save");
        secrets
            .set(
                &SecretKey::provider_api_key(&provider_id),
                SecretValue::new("placeholder-api-key").expect("secret"),
            )
            .expect("set");
        let prep = ProviderLaunchPrep::new(
            settings,
            secrets,
            SearchRoots::new(root.path().join("empty-home"), Vec::new()),
        );
        (root, cli, prep)
    }

    #[tokio::test]
    async fn claude_launch_runs_the_adapter_downloaded_with_claude() {
        let (root, _cli, prep) = prep_with_binary("claude", "claude").await;
        let providers = root.path().join("providers");
        let installed = providers.join("claude").join("2.1.0");
        fs::create_dir_all(&installed).expect("dirs");
        let adapter = installed.join(adapter_file_name());
        fs::write(&adapter, b"bin").expect("adapter");
        let mut prep = prep.with_providers_root(providers);
        prep.adapter = prep.adapter.users_own(|| None);
        let mut spec = spec_for("claude");

        prep.prepare(&mut spec).await.expect("prepare");

        assert_eq!(spec.binary_override.as_deref(), Some(adapter.as_path()));
    }

    #[tokio::test]
    async fn claude_launch_sets_executable_and_api_key() {
        let (_root, cli, prep) = prep_with_binary("claude", "claude").await;
        let mut spec = spec_for("claude");
        prep.prepare(&mut spec).await.expect("prepare");
        assert_eq!(
            spec.extra_env.get("ANTHROPIC_API_KEY"),
            Some("placeholder-api-key")
        );
        assert_eq!(
            spec.extra_env.get("CLAUDE_CODE_EXECUTABLE"),
            Some(cli.display().to_string()).as_deref()
        );
        assert!(spec.binary_override.is_none());
        let rendered = format!("{spec:?}");
        assert!(!rendered.contains("placeholder-api-key"));
    }

    #[tokio::test]
    async fn cursor_launch_overrides_binary_and_sets_api_key() {
        let (_root, cli, prep) = prep_with_binary("cursor", "cursor-agent").await;
        let mut spec = spec_for("cursor");
        prep.prepare(&mut spec).await.expect("prepare");
        assert_eq!(spec.binary_override.as_deref(), Some(cli.as_path()));
        assert_eq!(
            spec.extra_env.get("CURSOR_API_KEY"),
            Some("placeholder-api-key")
        );
        assert!(!format!("{spec:?}").contains("placeholder-api-key"));
    }

    #[tokio::test]
    async fn opencode_launch_overrides_binary_without_api_key_env() {
        let (_root, cli, prep) = prep_with_binary("opencode", "opencode").await;
        let mut spec = spec_for("opencode");
        prep.prepare(&mut spec).await.expect("prepare");
        assert_eq!(spec.binary_override.as_deref(), Some(cli.as_path()));
        assert!(spec.extra_env.get("CURSOR_API_KEY").is_none());
        assert!(spec.extra_env.get("ANTHROPIC_API_KEY").is_none());
    }

    #[test]
    fn launch_env_kind_is_profile_data() {
        let cursor = setup_spec_for("cursor").expect("cursor");
        assert!(matches!(
            cursor.launch,
            LaunchEnvKind::BinaryOverride {
                api_key_env: Some("CURSOR_API_KEY")
            }
        ));
        let opencode = setup_spec_for("opencode").expect("opencode");
        assert!(matches!(
            opencode.launch,
            LaunchEnvKind::BinaryOverride { api_key_env: None }
        ));
    }
}
