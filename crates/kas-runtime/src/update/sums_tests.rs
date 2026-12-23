#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::{MAX_SUMS_BYTES, Version, pick_archive, verify_signature};
use ed25519_dalek::{Signer, SigningKey};

const LINUX: &str = "x86_64-unknown-linux-gnu";
const WIN: &str = "x86_64-pc-windows-msvc";

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn public(seed: u8) -> [u8; 32] {
    key(seed).verifying_key().to_bytes()
}

fn sign(seed: u8, data: &[u8]) -> Vec<u8> {
    key(seed).sign(data).to_bytes().to_vec()
}

#[test]
fn accepts_a_good_signature() {
    let sig = sign(1, b"sums");
    assert!(verify_signature(b"sums", &sig, &[public(1)]).is_ok());
}

#[test]
fn rejects_a_wrong_key() {
    let sig = sign(1, b"sums");
    assert!(verify_signature(b"sums", &sig, &[public(2)]).is_err());
}

#[test]
fn accepts_the_second_key_slot() {
    let sig = sign(2, b"sums");
    assert!(verify_signature(b"sums", &sig, &[public(1), public(2)]).is_ok());
}

#[test]
fn an_all_zero_key_never_matches() {
    let sig = sign(1, b"sums");
    assert!(verify_signature(b"sums", &sig, &[[0; 32]]).is_err());
    assert!(verify_signature(b"sums", &sig, &[[0; 32], public(1)]).is_ok());
}

#[test]
fn rejects_tampered_data_and_signature() {
    let sig = sign(1, b"sums");
    assert!(verify_signature(b"sumz", &sig, &[public(1)]).is_err());
    let mut bad = sig;
    bad[10] ^= 1;
    assert!(verify_signature(b"sums", &bad, &[public(1)]).is_err());
}

#[test]
fn rejects_wrong_signature_length_and_oversize_sums() {
    let sig = sign(1, b"sums");
    assert!(verify_signature(b"sums", &sig[..63], &[public(1)]).is_err());
    let mut long = sig;
    long.push(0);
    assert!(verify_signature(b"sums", &long, &[public(1)]).is_err());
    assert!(verify_signature(b"sums", &[], &[public(1)]).is_err());
    let big = vec![b'a'; MAX_SUMS_BYTES + 1];
    let sig = sign(1, &big);
    assert!(verify_signature(&big, &sig, &[public(1)]).is_err());
}

fn hash(c: char) -> String {
    c.to_string().repeat(64)
}

#[test]
fn picks_our_triple_and_never_the_app_archive() {
    let sums = format!(
        "{}  kas-app-1.2.0-{LINUX}.tar.gz\n{}  kas-1.2.0-{LINUX}.tar.gz\n{}  kas-1.2.0-{WIN}.zip\n",
        hash('a'),
        hash('b'),
        hash('c')
    );
    let file = pick_archive(&sums, LINUX).unwrap();
    assert_eq!(file.name, format!("kas-1.2.0-{LINUX}.tar.gz"));
    assert_eq!(file.sha256, hash('b'));
    assert_eq!(file.version, Version::parse("1.2.0").unwrap());
    assert_eq!(pick_archive(&sums, WIN).unwrap().sha256, hash('c'));
}

#[test]
fn missing_triple_or_bad_lines_give_nothing() {
    let sums = format!(
        "{}  kas-1.2.0-{LINUX}.tar.gz\nzz  kas-1.2.1-{LINUX}.tar.gz\n{}  kas-1.2.3-beta-{LINUX}.tar.gz\n\
         {}  kas-1.2.0-extra-{LINUX}.tar.gz\n",
        hash('a'),
        hash('b'),
        hash('c')
    );
    assert!(pick_archive(&sums, "aarch64-apple-darwin").is_none());
    assert_eq!(
        pick_archive(&sums, LINUX).unwrap().version.to_string(),
        "1.2.0"
    );
    assert!(pick_archive("", LINUX).is_none());
}

#[test]
fn picks_the_highest_version_and_accepts_binary_marker() {
    let sums = format!(
        "{}  kas-1.9.0-{LINUX}.tar.gz\n{} *kas-1.10.0-{LINUX}.tar.gz\n",
        hash('a'),
        hash('B')
    );
    let file = pick_archive(&sums, LINUX).unwrap();
    assert_eq!(file.version.to_string(), "1.10.0");
    assert_eq!(file.sha256, hash('b'));
}
