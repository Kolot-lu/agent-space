//! The public keys release checksum lists are verified against.

/// Update keys: slot 0 is the release key, slot 1 is the rotation slot (all zeros never matches).
///
/// Slot 1 takes its value from the build-time variable `KAS_UPDATE_TEST_KEY` (64 hex digits) so an
/// end-to-end test build can trust a throwaway key. `xtask dist` refuses to build with the variable
/// set unless it gets `--test-key`, and the release workflow never sets it.
pub const UPDATE_KEYS: [[u8; 32]; 2] = [
    decode_key("79b5b1842088dd39e50ecfa6bbc0ada1b5f43373fb839c1be6b54c22f46f13bb"),
    rotation_key(option_env!("KAS_UPDATE_TEST_KEY")),
];

/// The key of the rotation slot: the build-time test key, or zeros (never matches) without one.
const fn rotation_key(test_key: Option<&str>) -> [u8; 32] {
    match test_key {
        Some(hex) => decode_key(hex),
        None => [0; 32],
    }
}

/// Decodes a 64-digit lower-case hex key at compile time; a malformed key decodes to zeros,
/// which never verifies anything.
const fn decode_key(hex: &str) -> [u8; 32] {
    let digits = hex.as_bytes();
    let mut key = [0_u8; 32];
    if digits.len() != 64 {
        return key;
    }
    let mut index = 0;
    while index < 32 {
        let (high, low) = (nibble(digits[2 * index]), nibble(digits[2 * index + 1]));
        let (Some(high), Some(low)) = (high, low) else {
            return [0; 32];
        };
        key[index] = (high << 4) | low;
        index += 1;
    }
    key
}

const fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_key_decodes_to_its_bytes() {
        assert_eq!(UPDATE_KEYS[0][0], 0x79);
        assert_eq!(UPDATE_KEYS[0][1], 0xb5);
        assert_eq!(UPDATE_KEYS[0][31], 0xbb);
    }

    #[test]
    fn the_rotation_slot_is_empty_without_a_test_key() {
        if option_env!("KAS_UPDATE_TEST_KEY").is_none() {
            assert_eq!(UPDATE_KEYS[1], [0; 32]);
        }
    }

    #[test]
    fn the_rotation_slot_takes_the_build_time_test_key() {
        let hex = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let key = rotation_key(Some(hex));
        assert_eq!(key[0], 0x00);
        assert_eq!(key[1], 0x11);
        assert_eq!(key[15], 0xff);
        assert_eq!(key[31], 0xff);
        assert_eq!(rotation_key(None), [0; 32]);
        assert_eq!(rotation_key(Some("not hex")), [0; 32]);
    }

    #[test]
    fn a_malformed_key_decodes_to_zeros() {
        assert_eq!(decode_key("xyz"), [0; 32]);
        assert_eq!(decode_key(&"g".repeat(64)), [0; 32]);
    }
}
