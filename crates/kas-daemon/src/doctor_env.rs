//! Doctor lines for provider `.env*` deny enforcement.

use kas_app::{EnvDenyStyle, ProviderAvailability, ProviderInfo};

/// One Doctor line per available provider describing `.env*` deny enforcement.
#[must_use]
pub(crate) fn env_deny_lines(providers: &[ProviderInfo]) -> Vec<String> {
    providers
        .iter()
        .filter(|info| info.availability == ProviderAvailability::Available)
        .map(format_env_deny_line)
        .collect()
}

fn format_env_deny_line(info: &ProviderInfo) -> String {
    match info.env_deny {
        Some(EnvDenyStyle::ClaudeSessionSettings) => {
            format!("env deny: {} reads blocked (session settings)", info.id)
        }
        Some(EnvDenyStyle::CursorCliConfig) => {
            format!(
                "env deny: {} reads blocked in worktrees (.cursor/cli.json)",
                info.id
            )
        }
        Some(EnvDenyStyle::OpenCodeConfig) => {
            format!("env deny: {} reads blocked (launch config)", info.id)
        }
        None => format!("env deny: {} relies on the agent rule only", info.id),
    }
}

#[cfg(test)]
mod tests {
    use super::env_deny_lines;
    use kas_app::{EnvDenyStyle, ProviderAvailability, ProviderInfo};
    use kas_domain::ProviderId;

    fn listed(
        id: &str,
        env_deny: Option<EnvDenyStyle>,
        availability: ProviderAvailability,
    ) -> ProviderInfo {
        ProviderInfo {
            id: ProviderId::new(id).expect("id"),
            display_name: id.to_owned(),
            supports_mcp: true,
            availability,
            skills_dir: None,
            env_deny,
        }
    }

    #[test]
    fn env_deny_lines_cover_every_variant() {
        let lines = env_deny_lines(&[
            listed(
                "claude",
                Some(EnvDenyStyle::ClaudeSessionSettings),
                ProviderAvailability::Available,
            ),
            listed(
                "cursor",
                Some(EnvDenyStyle::CursorCliConfig),
                ProviderAvailability::Available,
            ),
            listed(
                "opencode",
                Some(EnvDenyStyle::OpenCodeConfig),
                ProviderAvailability::Available,
            ),
            listed("fake", None, ProviderAvailability::Available),
            listed("codex", None, ProviderAvailability::Planned),
        ]);
        assert_eq!(
            lines,
            [
                "env deny: claude reads blocked (session settings)",
                "env deny: cursor reads blocked in worktrees (.cursor/cli.json)",
                "env deny: opencode reads blocked (launch config)",
                "env deny: fake relies on the agent rule only",
            ]
        );
    }
}
