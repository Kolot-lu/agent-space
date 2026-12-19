//! Standard base64 encode/decode for protocol payloads.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use kas_app::AppError;

/// Encodes bytes as standard base64 (with `=` padding).
#[must_use]
pub(crate) fn encode(input: &[u8]) -> String {
    STANDARD.encode(input)
}

/// Decodes standard base64.
///
/// # Errors
/// [`AppError::Validation`] when `input` is not valid base64.
pub(crate) fn decode(input: &str) -> Result<Vec<u8>, AppError> {
    STANDARD
        .decode(input)
        .map_err(|_| AppError::Validation("Attachment data is not valid base64".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_known_vectors() {
        assert_eq!(encode(b""), "");
        assert_eq!(encode(b"f"), "Zg==");
        assert_eq!(encode(b"fo"), "Zm8=");
        assert_eq!(encode(b"foo"), "Zm9v");
        assert_eq!(encode(b"foob"), "Zm9vYg==");
        assert_eq!(encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn decode_rejects_invalid_text() {
        assert!(decode("!!!").is_err());
        assert_eq!(decode("Zm9v").expect("valid"), b"foo");
    }
}
