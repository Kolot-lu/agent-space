//! Request and result types for [`super::SecretsService`].

use kas_domain::{RoleFilter, SecretEnv, SecretName, SecretScope};

/// Fields required to create a secret. The value is passed separately.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSecret {
    /// Env-var style name.
    pub name: SecretName,
    /// Short description shown to agents.
    pub description: String,
    /// Project or repo scope.
    pub scope: SecretScope,
    /// Environment label.
    pub env: SecretEnv,
    /// Who may use the secret. `None` means every role.
    pub roles: Option<RoleFilter>,
}
