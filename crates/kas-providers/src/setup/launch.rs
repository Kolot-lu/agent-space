//! Injects the resolved CLI path and API key into a [`LaunchSpec`](kas_app::LaunchSpec).

use super::detect::{SearchRoots, preferred_install};
use super::resolve::resolve_chosen_or_existing;
use crate::profiles::resolve_env_override;
use kas_app::{AppResult, LaunchPrep, LaunchSpec, SecretStore, SettingsRepo};
use kas_domain::{ProviderId, SecretKey, SecretValue};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Reads the stored binary and keychain, then fills `binary_override` and `extra_env`.
pub struct ProviderLaunchPrep {
    settings: Arc<dyn SettingsRepo>,
    secrets: Arc<dyn SecretStore>,
    roots: SearchRoots,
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
        }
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
        Ok(())
    }
}

fn existing_cli(provider: &ProviderId, roots: &SearchRoots) -> Option<PathBuf> {
    if provider.as_str() == "cursor"
        && let Some(path) = resolve_env_override("KAS_CURSOR_AGENT")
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
    match provider.as_str() {
        "claude" => {
            if let Some(path) = cli {
                spec.extra_env
                    .insert("CLAUDE_CODE_EXECUTABLE", path.display().to_string());
            }
            if let Some(value) = secret {
                spec.extra_env.insert("ANTHROPIC_API_KEY", value.expose());
            }
        }
        "cursor" => {
            if let Some(path) = cli {
                spec.binary_override = Some(path.to_path_buf());
            }
            if let Some(value) = secret {
                spec.extra_env.insert("CURSOR_API_KEY", value.expose());
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_app::testing::{FakeSettingsRepo, InMemorySecretStore};
    use kas_app::{LaunchSpec, ProcessEnv};
    use kas_domain::{AgentId, ModelChoice, ModelId, PermissionMode, SecretValue};
    use std::fs;
    use uuid::Uuid;

    fn spec_for(provider: &str) -> LaunchSpec {
        LaunchSpec {
            agent_id: AgentId::from_uuid(Uuid::from_u128(1)),
            model: ModelChoice {
                provider: ProviderId::new(provider).expect("provider"),
                model: ModelId::new("model").expect("model"),
                reasoning_effort: None,
            },
            permission_mode: PermissionMode::Manual,
            cwd: std::env::temp_dir(),
            resume_session: None,
            mcp: None,
            binary_override: None,
            extra_env: ProcessEnv::new(),
        }
    }

    #[tokio::test]
    async fn claude_launch_sets_executable_and_api_key() {
        let root = tempfile::tempdir().expect("temp");
        let cli = root.path().join("claude");
        fs::write(&cli, b"bin").expect("cli");
        let settings = Arc::new(FakeSettingsRepo::new());
        let secrets = Arc::new(InMemorySecretStore::new());
        let provider = ProviderId::new("claude").expect("provider");
        settings
            .save_provider_binary(&provider, &cli)
            .await
            .expect("save");
        secrets
            .set(
                &SecretKey::provider_api_key(&provider),
                SecretValue::new("placeholder-api-key").expect("secret"),
            )
            .expect("set");
        let prep = ProviderLaunchPrep::new(
            settings,
            secrets,
            SearchRoots::new(root.path().join("empty-home"), Vec::new()),
        );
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
        let root = tempfile::tempdir().expect("temp");
        let cli = root.path().join("cursor-agent");
        fs::write(&cli, b"bin").expect("cli");
        let settings = Arc::new(FakeSettingsRepo::new());
        let secrets = Arc::new(InMemorySecretStore::new());
        let provider = ProviderId::new("cursor").expect("provider");
        settings
            .save_provider_binary(&provider, &cli)
            .await
            .expect("save");
        secrets
            .set(
                &SecretKey::provider_api_key(&provider),
                SecretValue::new("placeholder-api-key").expect("secret"),
            )
            .expect("set");
        let prep = ProviderLaunchPrep::new(
            settings,
            secrets,
            SearchRoots::new(root.path().join("empty-home"), Vec::new()),
        );
        let mut spec = spec_for("cursor");
        prep.prepare(&mut spec).await.expect("prepare");
        assert_eq!(spec.binary_override.as_deref(), Some(cli.as_path()));
        assert_eq!(
            spec.extra_env.get("CURSOR_API_KEY"),
            Some("placeholder-api-key")
        );
        assert!(!format!("{spec:?}").contains("placeholder-api-key"));
    }
}
