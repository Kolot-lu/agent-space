//! Unit tests for remote value types.

use super::*;
use time::OffsetDateTime;

#[test]
fn code_normalizes_case_dashes_and_spaces() {
    let a = PairingCode::parse("abcde-fghjk").expect("valid");
    let b = PairingCode::parse("ABCDEFGHJK").expect("valid");
    let c = PairingCode::parse(" abcde fghjk ").expect("valid");
    assert_eq!(a, b);
    assert_eq!(a, c);
    assert_eq!(a.display(), "ABCDE-FGHJK");
}

#[test]
fn code_rejects_bad_length_and_letters() {
    assert!(PairingCode::parse("ABCDE").is_err());
    assert!(PairingCode::parse("ABCDEFGHJKM").is_err());
    assert!(PairingCode::parse("ABCDEFGHIK").is_err());
    assert!(PairingCode::parse("ABCDEFGHJU").is_err());
}

#[test]
fn key_roundtrips_and_hides_debug() {
    let key = ClientKey::from_bytes([7; 32]);
    assert_eq!(ClientKey::from_b64(&key.to_b64()).expect("roundtrip"), key);
    assert_eq!(format!("{key:?}"), "ClientKey(***)");
    assert!(ClientKey::from_b64("AAAA").is_err());
}

#[test]
fn ct_eq_compares_bytes() {
    assert!(ct_eq(b"abc", b"abc"));
    assert!(!ct_eq(b"abc", b"abd"));
    assert!(!ct_eq(b"abc", b"ab"));
}

#[test]
fn client_name_is_validated() {
    let key = ClientKey::from_bytes([1; 32]);
    let now = OffsetDateTime::UNIX_EPOCH;
    assert!(PairedClient::new(key, "  ", DevicePermission::Full, now).is_err());
    assert!(PairedClient::new(key, &"x".repeat(65), DevicePermission::Full, now).is_err());
    let client = PairedClient::new(key, " laptop ", DevicePermission::ViewOnly, now).expect("ok");
    assert_eq!(client.name(), "laptop");
    assert!(!client.is_revoked());
    assert!(client.revoked(now).is_revoked());
}
