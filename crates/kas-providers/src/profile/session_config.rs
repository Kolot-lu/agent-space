//! ACP `session/set_config_option` mappings carried as profile data.

use kas_domain::{ModelId, PermissionMode};

/// Domain permission mode → provider ACP `mode` config values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeConfigMap {
    /// [`PermissionMode::Manual`].
    pub manual: &'static str,
    /// [`PermissionMode::AcceptEdits`].
    pub accept_edits: &'static str,
    /// [`PermissionMode::Auto`].
    pub auto: &'static str,
}

impl ModeConfigMap {
    /// Resolves the ACP `mode` config value for `mode`.
    #[must_use]
    pub const fn value(self, mode: PermissionMode) -> &'static str {
        match mode {
            PermissionMode::Manual => self.manual,
            PermissionMode::AcceptEdits => self.accept_edits,
            PermissionMode::Auto => self.auto,
        }
    }
}

/// How a domain model id is written into ACP `configId=model`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelConfigStyle {
    /// Pass the domain model string through unchanged.
    Passthrough,
    /// Map empty / `auto` / `default` onto `default_value`; otherwise pass through.
    NormalizeDefault {
        /// Replacement when the model id is empty, `auto`, or `default`.
        default_value: &'static str,
    },
}

impl ModelConfigStyle {
    /// Maps `model` onto the ACP `model` config string.
    #[must_use]
    pub fn value(self, model: &ModelId) -> String {
        match self {
            Self::Passthrough => model.as_str().to_owned(),
            Self::NormalizeDefault { default_value } => {
                let value = model.as_str();
                if value.is_empty() || value == "auto" || value == "default" {
                    default_value.to_owned()
                } else {
                    value.to_owned()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_map_is_pure_data() {
        let map = ModeConfigMap {
            manual: "plan",
            accept_edits: "build",
            auto: "build",
        };
        assert_eq!(map.value(PermissionMode::Manual), "plan");
        assert_eq!(map.value(PermissionMode::AcceptEdits), "build");
        assert_eq!(map.value(PermissionMode::Auto), "build");
    }

    #[test]
    fn model_style_normalize_default() {
        let style = ModelConfigStyle::NormalizeDefault {
            default_value: "default[]",
        };
        assert_eq!(
            style.value(&ModelId::new("default").expect("id")),
            "default[]"
        );
        assert_eq!(
            style.value(&ModelId::new("composer-2.5").expect("id")),
            "composer-2.5"
        );
        assert_eq!(
            ModelConfigStyle::Passthrough.value(&ModelId::new("opencode/big-pickle").expect("id")),
            "opencode/big-pickle"
        );
    }
}
