//! OS keychain adapter. Tests use an in-memory [`kas_app::SecretStore`] instead.

use kas_app::{AppError, AppResult, SecretStore};
use kas_domain::{SecretKey, SecretValue};

/// User-facing message when the OS has no usable keychain backend.
pub(crate) const NO_KEYCHAIN_MESSAGE: &str =
    "This system has no keychain available, so the API key can't be stored.";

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

    fn entry(&self, key: &SecretKey) -> Result<keyring::Entry, keyring::Error> {
        // Every call may show a password prompt; the item name (never the value) says which.
        tracing::info!(item = key.as_str(), "secrets: keychain call");
        keyring::Entry::new(&self.service, key.as_str())
    }
}

impl SecretStore for KeyringSecretStore {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        let entry = match self.entry(key) {
            Ok(entry) => entry,
            Err(err) => return map_read_miss(&err),
        };
        match entry.get_password() {
            Ok(value) => SecretValue::new(value).map(Some).map_err(AppError::Domain),
            Err(err) => map_read_miss(&err),
        }
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        let entry = match self.entry(key) {
            Ok(entry) => entry,
            Err(err) => return Err(map_write_error(&err)),
        };
        entry
            .set_password(value.expose())
            .map_err(|err| map_write_error(&err))
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        let entry = match self.entry(key) {
            Ok(entry) => entry,
            Err(keyring::Error::NoEntry) => return Ok(()),
            Err(err) => return Err(map_write_error(&err)),
        };
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(map_write_error(&err)),
        }
    }
}

/// True when `error` is the keychain backend reporting that it cannot be used.
#[must_use]
pub(crate) fn is_no_keychain(error: &AppError) -> bool {
    matches!(error, AppError::Runtime(message) if message == NO_KEYCHAIN_MESSAGE)
}

/// Maps a missing keychain read to `Ok(None)`. Unavailable backends return the
/// specific no-keychain error so [`super::SecretStoreChain`] can fall back.
fn map_read_miss(err: &keyring::Error) -> AppResult<Option<SecretValue>> {
    if matches!(err, keyring::Error::NoEntry) {
        return Ok(None);
    }
    if is_unavailable(err) {
        return Err(AppError::Runtime(NO_KEYCHAIN_MESSAGE.to_owned()));
    }
    Err(map_keyring(err))
}

fn map_write_error(err: &keyring::Error) -> AppError {
    if is_unavailable(err) {
        return AppError::Runtime(NO_KEYCHAIN_MESSAGE.to_owned());
    }
    map_keyring(err)
}

fn is_unavailable(err: &keyring::Error) -> bool {
    matches!(
        err,
        keyring::Error::PlatformFailure(_) | keyring::Error::NoStorageAccess(_)
    )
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
    use super::*;
    use keyring::credential::CredentialPersistence;
    use keyring::default::default_credential_builder;

    fn platform_failure() -> keyring::Error {
        keyring::Error::PlatformFailure(Box::new(std::io::Error::other("no secret service")))
    }

    fn no_storage_access() -> keyring::Error {
        keyring::Error::NoStorageAccess(Box::new(std::io::Error::other("keychain locked")))
    }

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

    #[test]
    fn read_platform_failure_returns_no_keychain_error() {
        let err = map_read_miss(&platform_failure()).expect_err("unavailable");
        assert!(is_no_keychain(&err));
    }

    #[test]
    fn read_no_storage_access_returns_no_keychain_error() {
        let err = map_read_miss(&no_storage_access()).expect_err("unavailable");
        assert!(is_no_keychain(&err));
    }

    #[test]
    fn read_no_entry_maps_to_missing() {
        let result = map_read_miss(&keyring::Error::NoEntry).expect("no entry");
        assert!(result.is_none());
    }

    #[test]
    fn write_platform_failure_returns_clear_message() {
        let err = map_write_error(&platform_failure());
        assert!(matches!(err, AppError::Runtime(ref message) if message == NO_KEYCHAIN_MESSAGE));
    }

    #[test]
    fn write_no_storage_access_returns_clear_message() {
        let err = map_write_error(&no_storage_access());
        assert!(matches!(err, AppError::Runtime(ref message) if message == NO_KEYCHAIN_MESSAGE));
    }
}
