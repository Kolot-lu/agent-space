//! Ed25519 key file handling. The secret never leaves this module and is never logged.

use ed25519_dalek::{Signer, SigningKey};
use kas_domain::ClientKey;
use std::io::Write;
use std::path::Path;

/// Failure to create, read or parse a key file.
#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    /// Filesystem failure.
    #[error("key file i/o: {0}")]
    Io(#[from] std::io::Error),
    /// The file does not hold a valid key.
    #[error("key file is not a valid device key")]
    Invalid,
    /// The system random source failed.
    #[error("system random source failed")]
    Random,
}

/// An Ed25519 identity (daemon or client).
pub struct DeviceKeys {
    signing: SigningKey,
}

impl DeviceKeys {
    /// Loads the key at `path`, creating it (mode 0600) on first use.
    ///
    /// # Errors
    /// [`KeyError`] on I/O failure or a corrupt file.
    pub fn load_or_create(path: &Path) -> Result<Self, KeyError> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let keys = Self::parse(&text)?;
                // Other systems have no mode bits to tighten.
                #[cfg(unix)]
                restrict(path)?;
                Ok(keys)
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::create(path),
            Err(err) => Err(err.into()),
        }
    }

    /// Generates a new random identity without touching the filesystem.
    ///
    /// # Errors
    /// [`KeyError::Random`] when the system random source fails.
    pub fn generate() -> Result<Self, KeyError> {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|_| KeyError::Random)?;
        let keys = Self::from_seed(&seed);
        seed.fill(0);
        Ok(keys)
    }

    /// Builds an identity from a 32-byte seed.
    #[must_use]
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        Self {
            signing: SigningKey::from_bytes(seed),
        }
    }

    /// The public key.
    #[must_use]
    pub fn public_key(&self) -> ClientKey {
        ClientKey::from_bytes(self.signing.verifying_key().to_bytes())
    }

    /// The iroh endpoint secret of this identity, so the endpoint id equals [`Self::public_key`].
    pub(crate) fn endpoint_secret(&self) -> iroh::SecretKey {
        iroh::SecretKey::from_bytes(&self.signing.to_bytes())
    }

    /// Signs `message`.
    #[must_use]
    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.signing.sign(message).to_bytes()
    }

    fn create(path: &Path) -> Result<Self, KeyError> {
        let keys = Self::generate()?;
        let mut text = ClientKey::from_bytes(keys.signing.to_bytes()).to_b64();
        text.push('\n');
        // Exclusive create, then restrict the empty file before any secret is written.
        let mut file = std::fs::File::create_new(path)?;
        #[cfg(unix)]
        restrict(path)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        Ok(keys)
    }

    fn parse(text: &str) -> Result<Self, KeyError> {
        let seed = ClientKey::from_b64(text.trim()).map_err(|_| KeyError::Invalid)?;
        Ok(Self::from_seed(seed.as_bytes()))
    }
}

#[cfg(unix)]
fn restrict(path: &Path) -> Result<(), KeyError> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(path)?.permissions().mode();
    if mode & 0o077 != 0 {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_once_and_reloads_the_same_identity() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("device.key");
        let first = DeviceKeys::load_or_create(&path).expect("create");
        let second = DeviceKeys::load_or_create(&path).expect("load");
        assert_eq!(first.public_key(), second.public_key());
    }

    #[cfg(unix)]
    #[test]
    fn key_file_is_private_and_loosened_modes_are_fixed() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("device.key");
        DeviceKeys::load_or_create(&path).expect("create");
        let mode = |p: &Path| std::fs::metadata(p).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("chmod");
        DeviceKeys::load_or_create(&path).expect("load");
        assert_eq!(mode(&path), 0o600);
    }

    #[test]
    fn the_iroh_endpoint_id_is_the_device_public_key() {
        let keys = DeviceKeys::from_seed(&[7; 32]);
        let id = keys.endpoint_secret().public();
        assert_eq!(id.as_bytes(), keys.public_key().as_bytes());
    }

    #[test]
    fn corrupt_file_is_rejected() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("device.key");
        std::fs::write(&path, "nonsense").expect("write");
        assert!(matches!(
            DeviceKeys::load_or_create(&path),
            Err(KeyError::Invalid)
        ));
    }
}
