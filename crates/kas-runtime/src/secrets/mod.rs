//! Secret stores: OS keychain (default), encrypted file vault, and a fallback chain.

mod bundle;
mod bundle_data;
mod chain;
mod cipher;
mod file_vault;
mod keyring;

pub use bundle::KeychainBundleStore;
pub use chain::SecretStoreChain;
pub use file_vault::FileVaultSecretStore;
pub use keyring::KeyringSecretStore;
