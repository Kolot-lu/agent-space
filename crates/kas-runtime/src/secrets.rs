//! OS keychain adapter. Tests use an in-memory [`kas_app::SecretStore`] instead.

use kas_app::{AppError, AppResult, SecretStore};
use kas_domain::{SecretKey, SecretValue};

/// Stores secrets in the OS keychain under one service name.
///
/// Constructing this value does not read or write the keychain.
pub struct KeyringSecretStore {
    service: String,
}

impl KeyringSecretStore {
    /// Keychain service name, for example `agent-space`.
    #[must_use]
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, key: &SecretKey) -> AppResult<keyring::Entry> {
        keyring::Entry::new(&self.service, key.as_str()).map_err(|err| map_keyring(&err))
    }
}

impl SecretStore for KeyringSecretStore {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        let entry = self.entry(key)?;
        match entry.get_password() {
            Ok(value) => SecretValue::new(value).map(Some).map_err(AppError::Domain),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(map_keyring(&err)),
        }
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        self.entry(key)?
            .set_password(value.expose())
            .map_err(|err| map_keyring(&err))
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(map_keyring(&err)),
        }
    }
}

fn map_keyring(err: &keyring::Error) -> AppError {
    AppError::Runtime(format!("keychain request failed ({})", keyring_label(err)))
}

fn keyring_label(err: &keyring::Error) -> &'static str {
    match err {
        keyring::Error::NoEntry => "no entry",
        keyring::Error::NoStorageAccess(_) => "no storage access",
        keyring::Error::PlatformFailure(_) => "platform failure",
        keyring::Error::Ambiguous(_) => "ambiguous entry",
        _ => "keychain failure",
    }
}

#[cfg(test)]
mod tests {
    use keyring::credential::CredentialPersistence;
    use keyring::default::default_credential_builder;

    /// Guards against silently falling back to the in-memory mock (`EntryOnly`) or
    /// kernel-only keyutils (`UntilReboot`). Does not read or write any credential.
    #[test]
    fn default_credential_store_persists_until_delete() {
        assert!(
            matches!(
                default_credential_builder().persistence(),
                CredentialPersistence::UntilDelete
            ),
            "enable a platform keyring backend (apple-native / windows-native / \
             linux-native-sync-persistent); mock and UntilReboot stores are not acceptable"
        );
    }
}
