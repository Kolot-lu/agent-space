//! Detached `OpenPGP` signature checks against a pinned public key.

use kas_app::{AppError, AppResult};
use pgp::composed::{Deserializable, DetachedSignature, SignedPublicKey};
use pgp::types::KeyDetails;

/// Fingerprint of Anthropic's Claude Code release signing key (no spaces).
pub(super) const ANTHROPIC_FINGERPRINT: &str = "31DDDE24DDFAB679F42D7BD2BAA929FF1A7ECACE";

const ANTHROPIC_ASC: &str = include_str!("claude_code_release.asc");

/// Verifies `signature_armor` over `data` with the pinned Anthropic key.
///
/// # Errors
/// Returns when the key fingerprint mismatches or the signature is invalid.
pub(super) fn verify_anthropic_manifest(data: &[u8], signature_armor: &str) -> AppResult<()> {
    verify_with_asc(data, signature_armor, ANTHROPIC_ASC, ANTHROPIC_FINGERPRINT)
}

/// Verifies a detached signature with an armored public key whose fingerprint must match.
pub(super) fn verify_with_asc(
    data: &[u8],
    signature_armor: &str,
    public_asc: &str,
    expected_fingerprint: &str,
) -> AppResult<()> {
    let (key, _) = SignedPublicKey::from_string(public_asc)
        .map_err(|source| AppError::Provider(format!("parse OpenPGP public key: {source}")))?;
    let fingerprint = hex::encode(key.fingerprint().as_bytes());
    let expected = expected_fingerprint.replace(' ', "").to_ascii_lowercase();
    if fingerprint != expected {
        return Err(AppError::Provider(format!(
            "OpenPGP fingerprint mismatch: expected {expected}, got {fingerprint}"
        )));
    }
    let (sig, _) = DetachedSignature::from_string(signature_armor)
        .map_err(|source| AppError::Provider(format!("parse OpenPGP signature: {source}")))?;
    sig.verify(&key, data)
        .map_err(|source| AppError::Provider(format!("OpenPGP signature verify failed: {source}")))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::verify_with_asc;
    use pgp::composed::{
        ArmorOptions, DetachedSignature, KeyType, SecretKeyParamsBuilder, SignedPublicKey,
        SignedSecretKey,
    };
    use pgp::crypto::hash::HashAlgorithm;
    use pgp::types::{KeyDetails, Password};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    fn test_keypair(seed: u64, user_id: &str) -> (SignedSecretKey, String, String) {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let params = SecretKeyParamsBuilder::default()
            .key_type(KeyType::Ed25519)
            .can_sign(true)
            .primary_user_id(user_id.into())
            .build()
            .expect("params");
        let secret = params.generate(&mut rng).expect("generate");
        let public = SignedPublicKey::from(secret.clone());
        let fingerprint = hex::encode(public.fingerprint().as_bytes());
        let public_asc = public
            .to_armored_string(ArmorOptions::default())
            .expect("pub");
        (secret, public_asc, fingerprint)
    }

    fn sign_data(secret: &SignedSecretKey, data: &[u8], seed: u64) -> String {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        DetachedSignature::sign_binary_data(
            &mut rng,
            &**secret,
            &Password::empty(),
            HashAlgorithm::Sha256,
            data,
        )
        .expect("sign")
        .to_armored_string(ArmorOptions::default())
        .expect("armor")
    }

    #[test]
    fn verifies_detached_signature_with_test_key() {
        let (secret, public_asc, fingerprint) = test_keypair(42, "Kas Test <test@example.com>");
        let data = b"{\"version\":\"1.0.0\",\"platforms\":{}}";
        let armor = sign_data(&secret, data, 7);
        verify_with_asc(data, &armor, &public_asc, &fingerprint).expect("verify");
    }

    #[test]
    fn rejects_signature_from_a_different_key() {
        let (signer, _, _) = test_keypair(42, "Signer <signer@example.com>");
        let (_, other_asc, other_fp) = test_keypair(99, "Other <other@example.com>");
        let data = b"{\"version\":\"1.0.0\",\"platforms\":{}}";
        let armor = sign_data(&signer, data, 3);
        let err = verify_with_asc(data, &armor, &other_asc, &other_fp).expect_err("wrong key");
        assert!(
            err.to_string().contains("signature verify failed")
                || err.to_string().contains("fingerprint"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn rejects_modified_manifest_bytes() {
        let (secret, public_asc, fingerprint) = test_keypair(42, "Kas Test <test@example.com>");
        let data = b"{\"version\":\"1.0.0\",\"platforms\":{}}";
        let armor = sign_data(&secret, data, 7);
        let tampered = b"{\"version\":\"9.9.9\",\"platforms\":{}}";
        let err =
            verify_with_asc(tampered, &armor, &public_asc, &fingerprint).expect_err("tampered");
        assert!(
            err.to_string().contains("signature verify failed"),
            "unexpected error: {err}"
        );
    }
}
