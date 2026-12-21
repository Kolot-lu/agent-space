//! Mask known secret values and common encodings in text.

use super::{SecretName, SecretValue};
use std::borrow::Cow;
use std::fmt::{self, Debug, Formatter};

const MIN_MATCH_CHARS: usize = 4;
const RAW_ONLY_MAX_CHARS: usize = 7;
const MARK_PREFIX: &str = "‹secret:";
const MARK_SUFFIX: char = '›';

/// Replaces known secret forms with `‹secret:NAME›`.
///
/// Patterns are matched longest first, left to right. Values shorter than four
/// characters are ignored. An agent with a shell can still read a value it was
/// given; redaction keeps values out of stored text in normal use.
#[derive(Clone)]
pub struct Redactor {
    patterns: Vec<Pattern>,
}

#[derive(Clone)]
struct Pattern {
    form: String,
    name: String,
}

impl Redactor {
    /// Builds a redactor from secret names and values.
    #[must_use]
    pub fn new<'a>(values: impl IntoIterator<Item = (&'a SecretName, &'a SecretValue)>) -> Self {
        let mut patterns = Vec::new();
        for (name, value) in values {
            collect_forms(&mut patterns, name.as_str(), value.expose());
        }
        patterns.sort_by_key(|pattern| std::cmp::Reverse(pattern.form.len()));
        patterns.dedup_by(|left, right| left.form == right.form);
        Self { patterns }
    }

    /// Redactor that never matches.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            patterns: Vec::new(),
        }
    }

    /// Whether no pattern is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    /// Replaces every known form. Borrowed when nothing matched.
    #[must_use]
    pub fn redact<'t>(&self, text: &'t str) -> Cow<'t, str> {
        if self.patterns.is_empty() || text.is_empty() {
            return Cow::Borrowed(text);
        }
        let mut out = String::new();
        let mut index = 0;
        let mut matched = false;
        while index < text.len() {
            if let Some(pattern) = first_match(&self.patterns, &text[index..]) {
                matched = true;
                out.push_str(MARK_PREFIX);
                out.push_str(&pattern.name);
                out.push(MARK_SUFFIX);
                index += pattern.form.len();
            } else {
                let ch = text[index..].chars().next().unwrap_or('\0');
                out.push(ch);
                index += ch.len_utf8();
            }
        }
        if matched {
            Cow::Owned(out)
        } else {
            Cow::Borrowed(text)
        }
    }
}

impl Debug for Redactor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Redactor")
            .field("patterns", &self.patterns.len())
            .finish()
    }
}

fn first_match<'a>(patterns: &'a [Pattern], rest: &str) -> Option<&'a Pattern> {
    patterns
        .iter()
        .find(|pattern| rest.starts_with(&pattern.form))
}

fn collect_forms(patterns: &mut Vec<Pattern>, name: &str, raw: &str) {
    let chars = raw.chars().count();
    if chars < MIN_MATCH_CHARS {
        return;
    }
    push_form(patterns, name, raw);
    if let Some(stripped) = raw.strip_suffix('\n')
        && stripped.chars().count() >= MIN_MATCH_CHARS
    {
        push_form(patterns, name, stripped);
    }
    if chars <= RAW_ONLY_MAX_CHARS {
        return;
    }
    push_encoded(patterns, name, raw);
}

fn push_encoded(patterns: &mut Vec<Pattern>, name: &str, raw: &str) {
    for encoded in base64_forms(raw.as_bytes()) {
        if encoded != raw {
            push_form(patterns, name, &encoded);
        }
    }
    let percent = percent_encode(raw);
    if percent != raw {
        push_form(patterns, name, &percent);
    }
}

fn push_form(patterns: &mut Vec<Pattern>, name: &str, form: &str) {
    if form.is_empty() {
        return;
    }
    patterns.push(Pattern {
        form: form.to_owned(),
        name: name.to_owned(),
    });
}

fn base64_forms(bytes: &[u8]) -> [String; 4] {
    [
        encode_base64(bytes, false, true),
        encode_base64(bytes, false, false),
        encode_base64(bytes, true, true),
        encode_base64(bytes, true, false),
    ]
}

fn encode_base64(bytes: &[u8], url_safe: bool, pad: bool) -> String {
    const STD: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const URL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let alphabet = if url_safe { URL } else { STD };
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        let b0 = bytes[index];
        let b1 = bytes.get(index + 1).copied();
        let b2 = bytes.get(index + 2).copied();
        out.push(alphabet[(b0 >> 2) as usize] as char);
        out.push(alphabet[(((b0 & 0x03) << 4) | (b1.unwrap_or(0) >> 4)) as usize] as char);
        match (b1, b2) {
            (Some(mid), Some(last)) => {
                out.push(alphabet[(((mid & 0x0f) << 2) | (last >> 6)) as usize] as char);
                out.push(alphabet[(last & 0x3f) as usize] as char);
            }
            (Some(mid), None) => {
                out.push(alphabet[((mid & 0x0f) << 2) as usize] as char);
                if pad {
                    out.push('=');
                }
            }
            (None, _) => {
                if pad {
                    out.push('=');
                    out.push('=');
                }
            }
        }
        index += 3;
    }
    out
}

fn percent_encode(raw: &str) -> String {
    let mut out = String::new();
    for byte in raw.bytes() {
        if is_unreserved(byte) {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(hex_digit(byte >> 4));
            out.push(hex_digit(byte & 0x0f));
        }
    }
    out
}

fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~')
}

fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'A' + (nibble - 10)) as char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(value: &str) -> SecretName {
        SecretName::new(value).expect("name")
    }

    fn value(raw: &str) -> SecretValue {
        SecretValue::new(raw).expect("value")
    }

    #[test]
    fn base64_known_vectors() {
        assert_eq!(encode_base64(b"f", false, true), "Zg==");
        assert_eq!(encode_base64(b"fo", false, true), "Zm8=");
        assert_eq!(encode_base64(b"foo", false, true), "Zm9v");
        assert_eq!(encode_base64(b"f", false, false), "Zg");
        assert_eq!(encode_base64(&[0xfb, 0xff], true, true), "-_8=");
        assert_eq!(encode_base64(&[0xfb, 0xff], false, true), "+/8=");
    }

    #[test]
    fn percent_keeps_unreserved() {
        assert_eq!(percent_encode("ab-_.~Z9"), "ab-_.~Z9");
        assert_eq!(percent_encode("a b"), "a%20b");
    }

    #[test]
    fn masks_raw_base64_and_percent() {
        let secret_name = name("TOKEN");
        let secret = value("s3cr3t-value-for-tests+/");
        let redactor = Redactor::new([(&secret_name, &secret)]);
        let raw = "s3cr3t-value-for-tests+/";
        for form in std::iter::once(raw.to_owned()).chain(base64_forms(raw.as_bytes())) {
            let masked = redactor.redact(&form);
            assert_eq!(masked, "‹secret:TOKEN›", "{form}");
        }
        let percent = percent_encode(raw);
        assert_eq!(redactor.redact(&percent), "‹secret:TOKEN›");
        let with_nl = format!("{raw}\n");
        let named = name("TOKEN");
        let lined = value(&with_nl);
        let lined_redactor = Redactor::new([(&named, &lined)]);
        assert_eq!(lined_redactor.redact(raw), "‹secret:TOKEN›");
    }

    #[test]
    fn short_values_and_borrowed_text() {
        let tiny_name = name("TINY");
        let tiny = value("abc");
        let mid_name = name("MID");
        let mid = value("abcd");
        let redactor = Redactor::new([(&tiny_name, &tiny), (&mid_name, &mid)]);
        assert_eq!(redactor.redact("abc abcd"), "abc ‹secret:MID›");
        let encoded_mid = encode_base64(b"abcd", false, true);
        assert_eq!(redactor.redact(&encoded_mid), encoded_mid);
        let plain = "no secrets here";
        assert!(matches!(redactor.redact(plain), Cow::Borrowed(_)));
    }

    #[test]
    fn overlapping_values_prefer_longest() {
        let short_name = name("SHORT");
        let short = value("secret-value");
        let long_name = name("LONG");
        let long = value("secret-value-extra");
        let redactor = Redactor::new([(&short_name, &short), (&long_name, &long)]);
        assert_eq!(
            redactor.redact("x secret-value-extra y"),
            "x ‹secret:LONG› y"
        );
        let debug = format!("{redactor:?}");
        assert!(debug.starts_with("Redactor { patterns: "), "{debug}");
        assert!(!debug.contains("secret-value"), "{debug}");
    }
}
