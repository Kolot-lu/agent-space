//! Provider cards once the vault has opened.

use super::ProviderSetupService;
use crate::ports::ProviderAvailability;

impl ProviderSetupService {
    /// Call once the vault has opened: publishes every available provider's status, so cards
    /// that showed "checking" settle.
    ///
    /// Keys stored before the vault existed (one keychain item each) are deliberately not read
    /// here: every such item is its own password prompt, so reading them at start would turn one
    /// prompt into several. They move into the vault on their first real use.
    pub async fn vault_opened(&self) {
        for info in self.connector.providers() {
            if info.availability != ProviderAvailability::Available {
                continue;
            }
            match self.status(&info.id).await {
                Ok(status) => self.publish(status),
                Err(err) => tracing::warn!(provider = %info.id, %err, "provider status failed"),
            }
        }
    }
}
