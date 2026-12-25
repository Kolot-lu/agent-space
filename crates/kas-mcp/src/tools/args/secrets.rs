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

/// `propose_secret` arguments. The value goes to the vault, never into the changeset.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ProposeSecretArgs {
    /// Variable name, e.g. `DATABASE_URL`.
    pub name: String,
    /// The value: local or test credentials only, never production keys.
    pub value: String,
    /// What the value is for.
    #[serde(default)]
    pub description: String,
    /// Environment label; `default` when omitted.
    #[serde(default)]
    pub env: Option<String>,
    /// Repository id or name; the whole project when omitted.
    #[serde(default)]
    pub repo: Option<String>,
    /// Why it is proposed, shown to the user.
    #[serde(default)]
    pub reason: Option<String>,
}
