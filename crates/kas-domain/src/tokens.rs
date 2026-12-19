//! Token-count estimate for context-pack budgeting.

/// Estimates tokens as `ceil(len / 4)` on UTF-8 bytes, saturating at [`u32::MAX`].
///
/// Cyrillic text is about two bytes per character, which tracks real tokenizers
/// better than counting characters.
#[must_use]
pub fn estimate(text: &str) -> u32 {
    let bytes = u64::try_from(text.len()).unwrap_or(u64::MAX);
    u32::try_from(bytes.div_ceil(4)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::estimate;

    #[test]
    fn estimate_counts_utf8_bytes() {
        assert_eq!(estimate(""), 0);
        assert_eq!(estimate("abcd"), 1);
        assert_eq!(estimate("abcde"), 2);
        assert_eq!(estimate("привет"), 3);
    }
}
