//! Pure dotenv parser and `.env*` file-name helpers. Values stay in memory only.

use std::fmt::{self, Debug, Formatter};

/// Parsed dotenv file: key/value pairs plus the count of lines that were not valid.
///
/// [`Debug`] prints keys only so a value cannot leak through logs or test output.
#[derive(Clone, PartialEq, Eq)]
pub struct DotenvParse {
    /// `KEY` / value pairs in file order.
    pub entries: Vec<(String, String)>,
    /// Lines that were neither blank, a comment, nor a valid assignment.
    pub skipped_lines: usize,
}

impl Debug for DotenvParse {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let keys: Vec<&str> = self.entries.iter().map(|(key, _)| key.as_str()).collect();
        formatter
            .debug_struct("DotenvParse")
            .field("keys", &keys)
            .field("skipped_lines", &self.skipped_lines)
            .finish()
    }
}

/// Parses dotenv text: `#` comments, optional `export `, quoted and unquoted values.
///
/// Single quotes are literal. Double quotes honour `\n`, `\t`, `\"` and `\\`. Unquoted
/// values are trimmed and cut at the first ` #`. Invalid lines are skipped and counted.
#[must_use]
pub fn parse_dotenv(text: &str) -> DotenvParse {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut entries = Vec::new();
    let mut skipped_lines = 0;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(pair) = parse_line(line) {
            entries.push(pair);
        } else {
            skipped_lines += 1;
        }
    }
    DotenvParse {
        entries,
        skipped_lines,
    }
}

/// Environment label derived from a `.env*` file name.
///
/// `.env` → `default`, `.env.test` → `test`, `.env.test.local` → `test-local`.
/// Example suffixes (`.example`, `.sample`, `.template`, `.dist`) are ignored.
#[must_use]
pub fn env_label_for_file(name: &str) -> String {
    let file = file_name(name);
    let stem = strip_example_suffix(file);
    if stem.eq_ignore_ascii_case(".env") {
        return "default".to_owned();
    }
    let Some(rest) = stem
        .strip_prefix(".env.")
        .or_else(|| stem.strip_prefix(".ENV."))
    else {
        return "default".to_owned();
    };
    if rest.is_empty() {
        "default".to_owned()
    } else {
        rest.replace('.', "-").to_ascii_lowercase()
    }
}

/// True for `.env` and `.env.*` file names.
#[must_use]
pub fn is_env_file_name(name: &str) -> bool {
    name == ".env" || name.starts_with(".env.")
}

/// True when the file name ends with `.example`, `.sample`, `.template` or `.dist`.
#[must_use]
pub fn is_example_env_file(name: &str) -> bool {
    let file = file_name(name).to_ascii_lowercase();
    EXAMPLE_SUFFIXES.iter().any(|suffix| file.ends_with(suffix))
}

const EXAMPLE_SUFFIXES: [&str; 4] = [".example", ".sample", ".template", ".dist"];

fn parse_line(line: &str) -> Option<(String, String)> {
    let line = strip_export(line)?;
    let (key, rest) = split_key(line)?;
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('=')?;
    let value = parse_value(rest.trim_start())?;
    Some((key, value))
}

fn strip_export(line: &str) -> Option<&str> {
    let Some(rest) = line.strip_prefix("export") else {
        return Some(line);
    };
    if rest.is_empty() {
        return None;
    }
    let trimmed = rest.trim_start();
    if trimmed.len() == rest.len() {
        return Some(line);
    }
    Some(trimmed)
}

fn split_key(line: &str) -> Option<(String, &str)> {
    let mut chars = line.char_indices();
    let (_, first) = chars.next()?;
    if !is_key_start(first) {
        return None;
    }
    let mut end = first.len_utf8();
    for (index, ch) in chars {
        if is_key_continue(ch) {
            end = index + ch.len_utf8();
            continue;
        }
        return Some((line[..end].to_owned(), &line[index..]));
    }
    Some((line.to_owned(), ""))
}

fn parse_value(rest: &str) -> Option<String> {
    if rest.is_empty() {
        return Some(String::new());
    }
    let first = rest.chars().next()?;
    match first {
        '\'' => parse_quoted(rest, '\'', false),
        '"' => parse_quoted(rest, '"', true),
        _ => Some(unquoted_value(rest)),
    }
}

fn parse_quoted(rest: &str, quote: char, escapes: bool) -> Option<String> {
    let inner = rest.get(quote.len_utf8()..)?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == quote {
            return Some(out);
        }
        if escapes && ch == '\\' {
            out.push(unescape(chars.next()?));
            continue;
        }
        out.push(ch);
    }
    None
}

fn unescape(ch: char) -> char {
    match ch {
        'n' => '\n',
        't' => '\t',
        '"' => '"',
        '\\' => '\\',
        other => other,
    }
}

fn unquoted_value(rest: &str) -> String {
    let cut = rest.split_once(" #").map_or(rest, |(value, _)| value);
    cut.trim().to_owned()
}

fn is_key_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_key_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn file_name(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

fn strip_example_suffix(file: &str) -> &str {
    let lower = file.to_ascii_lowercase();
    for suffix in EXAMPLE_SUFFIXES {
        if lower.ends_with(suffix) {
            return &file[..file.len() - suffix.len()];
        }
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quotes_escapes_export_and_comments() {
        let parsed = parse_dotenv(
            "\
# header
export PLAIN=one
SINGLE='a\\nb # keep'
DOUBLE=\"line\\nnext\\t\\\"q\\\"\\\\\"
CUT=keep # drop
SPACED=  foo bar  
EMPTY=
",
        );
        assert_eq!(parsed.skipped_lines, 0);
        assert_eq!(
            parsed.entries,
            vec![
                ("PLAIN".into(), "one".into()),
                ("SINGLE".into(), "a\\nb # keep".into()),
                ("DOUBLE".into(), "line\nnext\t\"q\"\\".into()),
                ("CUT".into(), "keep".into()),
                ("SPACED".into(), "foo bar".into()),
                ("EMPTY".into(), String::new()),
            ]
        );
    }

    #[test]
    fn counts_invalid_lines() {
        let parsed = parse_dotenv("OK=1\nnot a line\n=novalue\nexport\nALSO=2\n");
        assert_eq!(parsed.skipped_lines, 3);
        assert_eq!(
            parsed.entries,
            vec![("OK".into(), "1".into()), ("ALSO".into(), "2".into())]
        );
    }

    #[test]
    fn debug_prints_keys_only() {
        let parsed = parse_dotenv("DATABASE_URL=postgres://fake-secret\n");
        let debug = format!("{parsed:?}");
        assert!(debug.contains("DATABASE_URL"));
        assert!(!debug.contains("postgres://fake-secret"));
        assert!(!debug.contains("fake-secret"));
    }

    #[test]
    fn env_labels_from_file_names() {
        assert_eq!(env_label_for_file(".env"), "default");
        assert_eq!(env_label_for_file(".env.test"), "test");
        assert_eq!(env_label_for_file(".env.test.local"), "test-local");
        assert_eq!(env_label_for_file(".env.local"), "local");
        assert_eq!(env_label_for_file("api/.env.example"), "default");
        assert_eq!(env_label_for_file(".env.test.example"), "test");
    }

    #[test]
    fn env_file_names() {
        assert!(is_env_file_name(".env"));
        assert!(is_env_file_name(".env.test"));
        assert!(is_env_file_name(".env.example"));
        assert!(!is_env_file_name("env"));
        assert!(!is_env_file_name(".environment"));
    }

    #[test]
    fn example_file_names() {
        assert!(is_example_env_file(".env.example"));
        assert!(is_example_env_file(".env.sample"));
        assert!(is_example_env_file("x/.env.template"));
        assert!(is_example_env_file(".env.dist"));
        assert!(!is_example_env_file(".env"));
        assert!(!is_example_env_file(".env.test"));
    }
}
