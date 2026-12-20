//! Secret listing tool arguments.

use schemars::JsonSchema;
use serde::Deserialize;

/// `list_secrets` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListSecretsArgs {
    /// Optional repository id. Project-scoped secrets are always included.
    #[serde(default)]
    pub repo: Option<String>,
    /// Optional environment label.
    #[serde(default)]
    pub env: Option<String>,
}
