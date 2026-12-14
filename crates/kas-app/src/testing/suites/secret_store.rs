//! Behaviour suite for [`SecretStore`].

use crate::ports::SecretStore;
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::{ProviderId, SecretKey, SecretValue};

/// Runs the generic [`SecretStore`] checks against `store`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub fn run(store: &dyn SecretStore) {
    let Some(provider) = unwrap_ok(ProviderId::new("claude")) else {
        return;
    };
    let key = SecretKey::provider_api_key(&provider);
    let Some(missing) = unwrap_ok(store.get(&key)) else {
        return;
    };
    assert!(missing.is_none());
    let Some(value) = unwrap_ok(SecretValue::new("placeholder-key")) else {
        return;
    };
    assert!(store.set(&key, value.clone()).is_ok());
    let Some(stored) = unwrap_ok(store.get(&key)) else {
        return;
    };
    assert!(stored.is_some());
    let Some(stored) = stored else {
        return;
    };
    assert_eq!(stored.expose(), "placeholder-key");
    assert_eq!(format!("{stored:?}"), "***");
    assert!(!format!("{stored:?}").contains("placeholder-key"));
    assert!(!format!("{stored}").contains("placeholder-key"));
    let Some(replacement) = unwrap_ok(SecretValue::new("placeholder-key-2")) else {
        return;
    };
    assert!(store.set(&key, replacement).is_ok());
    let Some(updated) = unwrap_ok(store.get(&key)) else {
        return;
    };
    assert_eq!(
        updated.as_ref().map(SecretValue::expose),
        Some("placeholder-key-2")
    );
    assert!(store.delete(&key).is_ok());
    let Some(cleared) = unwrap_ok(store.get(&key)) else {
        return;
    };
    assert!(cleared.is_none());
    assert!(store.delete(&key).is_ok());
}
