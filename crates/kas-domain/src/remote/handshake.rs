//! Byte strings signed during the device handshake.

use super::key::ClientKey;

const SERVER_PREFIX: &[u8] = b"kas-remote-v1|server|";
const CLIENT_PREFIX: &[u8] = b"kas-remote-v1|client|";

/// Message the daemon signs: prefix, client nonce, client public key.
#[must_use]
pub fn server_message(nonce_c: &[u8; 32], client_key: &ClientKey) -> Vec<u8> {
    join(SERVER_PREFIX, nonce_c, client_key)
}

/// Message the client signs: prefix, daemon nonce, daemon public key.
#[must_use]
pub fn client_message(nonce_s: &[u8; 32], daemon_key: &ClientKey) -> Vec<u8> {
    join(CLIENT_PREFIX, nonce_s, daemon_key)
}

fn join(prefix: &[u8], nonce: &[u8; 32], key: &ClientKey) -> Vec<u8> {
    let mut out = Vec::with_capacity(prefix.len() + 64);
    out.extend_from_slice(prefix);
    out.extend_from_slice(nonce);
    out.extend_from_slice(key.as_bytes());
    out
}
