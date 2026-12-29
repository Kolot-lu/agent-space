//! Fixed product catalog: provider ids, display names and availability.
//!
//! Launch profiles stay in [`crate::profile`]; a planned provider has no profile.

use kas_app::{EnvDenyStyle, ProviderAvailability, ProviderHealth, ProviderInfo};
use kas_domain::ProviderId;

/// One row of the known-provider catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KnownProvider {
    pub id: &'static str,
    pub display_name: &'static str,
    pub availability: ProviderAvailability,
}

/// Product list in UI display order. `fake` is appended only when registered.
pub(crate) const KNOWN_PROVIDERS: &[KnownProvider] = &[
    KnownProvider {
        id: "claude",
        display_name: "Claude Code",
        availability: ProviderAvailability::Available,
    },
    KnownProvider {
        id: "cursor",
        display_name: "Cursor Agent",
        availability: ProviderAvailability::Available,
    },
    KnownProvider {
        id: "codex",
        display_name: "Codex CLI",
        availability: ProviderAvailability::Planned,
    },
    KnownProvider {
        id: "opencode",
        display_name: "opencode",
        availability: ProviderAvailability::Available,
    },
    KnownProvider {
        id: "antigravity",
        display_name: "Antigravity CLI",
        availability: ProviderAvailability::Planned,
    },
    KnownProvider {
        id: "kimi",
        display_name: "Kimi Code",
        availability: ProviderAvailability::Planned,
    },
    KnownProvider {
        id: "grok",
        display_name: "Grok Build",
        availability: ProviderAvailability::Planned,
    },
    KnownProvider {
        id: "pi",
        display_name: "Pi",
        availability: ProviderAvailability::Planned,
    },
    KnownProvider {
        id: "devin",
        display_name: "Devin CLI",
        availability: ProviderAvailability::Planned,
    },
    KnownProvider {
        id: "muse",
        display_name: "Muse Code",
        availability: ProviderAvailability::Planned,
    },
    KnownProvider {
        id: "cline",
        display_name: "Cline",
        availability: ProviderAvailability::Planned,
    },
    KnownProvider {
        id: "copilot",
        display_name: "GitHub Copilot CLI",
        availability: ProviderAvailability::Planned,
    },
];

/// Testing-only provider, listed last when its binary is registered.
pub(crate) const FAKE_PROVIDER: KnownProvider = KnownProvider {
    id: "fake",
    display_name: "Fake agent (testing)",
    availability: ProviderAvailability::Available,
};

/// Name shown for `id`; the id itself when the catalog does not know it.
#[must_use]
pub(crate) fn display_name(id: &str) -> &str {
    lookup(id).map_or(id, |known| known.display_name)
}

/// Whether `provider` is in the catalog as planned (no launch profile yet).
#[must_use]
pub(crate) fn is_planned(provider: &ProviderId) -> bool {
    lookup(provider.as_str())
        .is_some_and(|known| matches!(known.availability, ProviderAvailability::Planned))
}

/// Health snapshot for a planned provider (`check` does not probe a binary).
#[must_use]
pub(crate) fn planned_health(provider: &ProviderId) -> ProviderHealth {
    ProviderHealth {
        provider: provider.clone(),
        installed: false,
        version: None,
        logged_in: None,
        problems: vec!["not supported yet".into()],
        fix_hint: None,
    }
}

/// Builds a catalog [`ProviderInfo`] for `known`, using `supports_mcp` from a profile when present.
#[must_use]
pub(crate) fn info(
    known: &KnownProvider,
    supports_mcp: bool,
    skills_dir: Option<String>,
    env_deny: Option<EnvDenyStyle>,
) -> Option<ProviderInfo> {
    let id = ProviderId::new(known.id).ok()?;
    Some(ProviderInfo {
        id,
        display_name: known.display_name.to_owned(),
        supports_mcp,
        availability: known.availability,
        skills_dir,
        env_deny,
    })
}

fn lookup(id: &str) -> Option<&'static KnownProvider> {
    KNOWN_PROVIDERS.iter().find(|known| known.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_order_ids_and_availability() {
        let rows: Vec<(&str, &str, ProviderAvailability)> = KNOWN_PROVIDERS
            .iter()
            .map(|known| (known.id, known.display_name, known.availability))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("claude", "Claude Code", ProviderAvailability::Available),
                ("cursor", "Cursor Agent", ProviderAvailability::Available),
                ("codex", "Codex CLI", ProviderAvailability::Planned),
                ("opencode", "opencode", ProviderAvailability::Available),
                (
                    "antigravity",
                    "Antigravity CLI",
                    ProviderAvailability::Planned
                ),
                ("kimi", "Kimi Code", ProviderAvailability::Planned),
                ("grok", "Grok Build", ProviderAvailability::Planned),
                ("pi", "Pi", ProviderAvailability::Planned),
                ("devin", "Devin CLI", ProviderAvailability::Planned),
                ("muse", "Muse Code", ProviderAvailability::Planned),
                ("cline", "Cline", ProviderAvailability::Planned),
                (
                    "copilot",
                    "GitHub Copilot CLI",
                    ProviderAvailability::Planned
                ),
            ]
        );
        assert_eq!(FAKE_PROVIDER.id, "fake");
        assert_eq!(FAKE_PROVIDER.display_name, "Fake agent (testing)");
        assert_eq!(FAKE_PROVIDER.availability, ProviderAvailability::Available);
    }

    #[test]
    fn planned_ids_are_detected() {
        let codex = ProviderId::new("codex").expect("id");
        let claude = ProviderId::new("claude").expect("id");
        assert!(is_planned(&codex));
        assert!(!is_planned(&claude));
    }
}
