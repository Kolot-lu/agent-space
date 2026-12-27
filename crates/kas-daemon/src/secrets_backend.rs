//! Which secret store the process uses: the OS keychain, or only the file vault.
//!
//! A development daemon runs with `KAS_SECRETS_BACKEND=file` so it never reads or writes the
//! keychain items of the daemon the user works with.

use kas_app::SecretStore;
use kas_runtime::{
    FileVaultSecretStore, KeychainBundleStore, KeyringSecretStore, SecretStoreChain,
};
use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;

/// Environment variable that selects the [`SecretsBackend`].
const ENV: &str = "KAS_SECRETS_BACKEND";

/// The only value [`ENV`] accepts.
const FILE_VALUE: &str = "file";

/// Where secret values are kept.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SecretsBackend {
    /// Vault bundle keyed by one keychain item; the file vault when the OS has no keychain.
    #[default]
    Keychain,
    /// Encrypted file vault inside the data dir only.
    File,
}

impl SecretsBackend {
    /// Reads `KAS_SECRETS_BACKEND`; unset selects [`Self::Keychain`].
    ///
    /// # Errors
    /// The variable holds anything but `file`.
    pub fn from_env() -> anyhow::Result<Self> {
        Self::parse(std::env::var_os(ENV).as_deref())
    }

    fn parse(value: Option<&OsStr>) -> anyhow::Result<Self> {
        match value {
            None => Ok(Self::Keychain),
            Some(value) if value == FILE_VALUE => Ok(Self::File),
            Some(value) => Err(anyhow::anyhow!(
                "{ENV} is `{}`; the only allowed value is `{FILE_VALUE}` (unset it to use the OS keychain)",
                value.display()
            )),
        }
    }

    /// Name shown by `kas doctor`.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Keychain => "OS keychain",
            Self::File => "file vault (KAS_SECRETS_BACKEND=file)",
        }
    }

    /// The secret store over `<data_dir>/secrets`.
    ///
    /// # Errors
    /// The file vault cannot be opened.
    pub(crate) fn open(self, data_dir: &Path) -> anyhow::Result<Arc<dyn SecretStore>> {
        self.open_with(data_dir, || KeyringSecretStore::new("agent-space"))
    }

    /// [`Self::open`] with the keychain injected; `keychain` is not called for [`Self::File`].
    fn open_with<K: SecretStore + 'static>(
        self,
        data_dir: &Path,
        keychain: impl FnOnce() -> K,
    ) -> anyhow::Result<Arc<dyn SecretStore>> {
        let dir = data_dir.join("secrets");
        Ok(match self {
            Self::File => Arc::new(FileVaultSecretStore::open(&dir)?),
            Self::Keychain => {
                let bundle = KeychainBundleStore::new(keychain(), &dir);
                Arc::new(SecretStoreChain::lazy(bundle, move || {
                    FileVaultSecretStore::open(&dir)
                }))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::SecretsBackend;
    use kas_app::testing::InMemorySecretStore;
    use kas_domain::{SecretKey, SecretValue};
    use std::ffi::OsStr;

    fn key() -> SecretKey {
        SecretKey::provider_api_key(&kas_domain::ProviderId::new("fake").expect("provider"))
    }

    fn value() -> SecretValue {
        SecretValue::new("test-value".to_owned()).expect("value")
    }

    #[test]
    fn unset_and_file_are_the_only_accepted_values() {
        let parse = |value: Option<&str>| SecretsBackend::parse(value.map(OsStr::new));
        assert_eq!(parse(None).unwrap(), SecretsBackend::Keychain);
        assert_eq!(parse(Some("file")).unwrap(), SecretsBackend::File);
        for bad in ["", "File", "keychain"] {
            let message = parse(Some(bad)).unwrap_err().to_string();
            assert!(message.contains("KAS_SECRETS_BACKEND"), "{message}");
            assert!(message.contains("`file`"), "{message}");
        }
    }

    #[test]
    fn file_keeps_values_in_the_data_dir_and_never_builds_the_keychain() {
        let data = tempfile::tempdir().expect("data dir");
        let store = SecretsBackend::File
            .open_with(data.path(), || -> InMemorySecretStore {
                panic!("the keychain store must not be built")
            })
            .expect("open");
        store.unlock().expect("unlock");
        store.set(&key(), value()).expect("set");
        let read = store.get(&key()).expect("get").expect("stored");
        assert_eq!(read.expose(), "test-value");
        assert!(data.path().join("secrets").join("vault.bin").is_file());
    }

    #[test]
    fn keychain_backend_keeps_the_bundle_over_the_keychain() {
        let data = tempfile::tempdir().expect("data dir");
        let mut built = false;
        let store = SecretsBackend::Keychain
            .open_with(data.path(), || {
                built = true;
                InMemorySecretStore::new()
            })
            .expect("open");
        assert!(built);
        assert!(!store.is_open(), "the bundle opens on first use");
        store.set(&key(), value()).expect("set");
        assert!(store.is_open());
        assert!(!data.path().join("secrets").join("vault.bin").exists());
    }
}
