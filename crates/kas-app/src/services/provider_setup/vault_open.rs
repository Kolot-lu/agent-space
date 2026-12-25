//! Provider cards once the vault has opened.

use super::ProviderSetupService;
use crate::ports::ProviderAvailability;
use crate::services::secrets::off_worker;
use kas_domain::SecretKey;

impl ProviderSetupService {
    /// Call once the vault has opened: moves API keys stored before the vault into it (a
    /// one-time read of each such keychain item) and publishes every available provider's
    /// status, so cards that showed "checking" settle.
    pub async fn vault_opened(&self) {
        for info in self.connector.providers() {
            if info.availability != ProviderAvailability::Available {
                continue;
            }
            let item = SecretKey::provider_api_key(&info.id);
            if let Err(err) = off_worker(&self.secrets, move |store| store.get(&item)).await {
                tracing::warn!(provider = %info.id, %err, "could not check a stored API key");
            }
            match self.status(&info.id).await {
                Ok(status) => self.publish(status),
                Err(err) => tracing::warn!(provider = %info.id, %err, "provider status failed"),
            }
        }
    }
}
