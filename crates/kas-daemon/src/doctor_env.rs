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
        Some(EnvDenyStyle::ClaudeSettings) => "env deny: enforced (claude settings)".to_owned(),
        Some(EnvDenyStyle::CursorIgnore) => "env deny: enforced (.cursorignore)".to_owned(),
        None => format!("env deny: not enforced for {}", info.id),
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
    fn env_deny_lines_cover_the_three_variants() {
        let lines = env_deny_lines(&[
            listed(
                "claude",
                Some(EnvDenyStyle::ClaudeSettings),
                ProviderAvailability::Available,
            ),
            listed(
                "cursor",
                Some(EnvDenyStyle::CursorIgnore),
                ProviderAvailability::Available,
            ),
            listed("fake", None, ProviderAvailability::Available),
            listed("codex", None, ProviderAvailability::Planned),
        ]);
        assert_eq!(
            lines,
            [
                "env deny: enforced (claude settings)",
                "env deny: enforced (.cursorignore)",
                "env deny: not enforced for fake",
            ]
        );
    }
}
