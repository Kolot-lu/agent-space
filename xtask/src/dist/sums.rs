//! `SHA256SUMS` handling: one `<sha256>  <file>` line per release file, sorted by name.

/// Formats one checksum line the way `sha256sum` prints it.
pub(super) fn format_line(hash: &str, name: &str) -> String {
    format!("{hash}  {name}")
}

/// Splits a checksum line into hash and file name (a leading `*` marks binary mode).
pub(super) fn parse_line(line: &str) -> Option<(&str, &str)> {
    let mut fields = line.split_whitespace();
    let hash = fields.next()?;
    let name = fields.next()?;
    Some((hash, name.strip_prefix('*').unwrap_or(name)))
}

/// Returns `existing` with the line for `name` replaced (or added), sorted by file name.
pub(super) fn upsert(existing: &str, hash: &str, name: &str) -> String {
    let mut entries: Vec<(String, String)> = existing
        .lines()
        .filter_map(parse_line)
        .filter(|(_, file)| *file != name)
        .map(|(h, file)| (file.to_owned(), h.to_owned()))
        .collect();
    entries.push((name.to_owned(), hash.to_owned()));
    entries.sort();
    let mut text = String::new();
    for (file, h) in entries {
        text.push_str(&format_line(&h, &file));
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{format_line, parse_line, upsert};

    const HASH_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const HASH_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    /// The lookup `scripts/install.sh` runs over `SHA256SUMS`, written in Rust.
    fn install_sh_lookup<'a>(
        sums: &'a str,
        prefix: &str,
        target: &str,
    ) -> Option<(&'a str, &'a str)> {
        let suffix = format!("-{target}.tar.gz");
        sums.lines().filter_map(parse_line).find(|(_, name)| {
            name.starts_with(prefix)
                && name
                    .strip_prefix("kas-")
                    .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
                && name.ends_with(&suffix)
        })
    }

    #[test]
    fn line_has_two_spaces_between_hash_and_name() {
        assert_eq!(
            format_line(HASH_A, "kas-1.0.0-x.tar.gz"),
            format!("{HASH_A}  kas-1.0.0-x.tar.gz")
        );
    }

    #[test]
    fn parse_accepts_binary_marker() {
        assert_eq!(
            parse_line(&format!("{HASH_A} *f.zip")),
            Some((HASH_A, "f.zip"))
        );
        assert_eq!(parse_line(""), None);
    }

    #[test]
    fn rerun_replaces_the_line_and_keeps_one_per_file() {
        let first = upsert("", HASH_A, "kas-1.0.0-t.tar.gz");
        let second = upsert(&first, HASH_B, "kas-1.0.0-t.tar.gz");
        assert_eq!(second, format!("{HASH_B}  kas-1.0.0-t.tar.gz\n"));
    }

    #[test]
    fn lines_stay_sorted_by_name() {
        let text = upsert(&upsert("", HASH_A, "kas-b.zip"), HASH_B, "kas-a.zip");
        let names: Vec<_> = text
            .lines()
            .filter_map(parse_line)
            .map(|(_, n)| n)
            .collect();
        assert_eq!(names, ["kas-a.zip", "kas-b.zip"]);
    }

    #[test]
    fn install_sh_rule_never_takes_the_app_for_the_daemon() {
        let target = "aarch64-apple-darwin";
        // Written in this order on purpose: the app line comes first.
        let sums = format!(
            "{HASH_A}  kas-app-1.0.0-{target}.tar.gz\n{HASH_B}  kas-1.0.0-{target}.tar.gz\n"
        );
        let found = install_sh_lookup(&sums, "kas-", target).expect("daemon line");
        assert_eq!(found, (HASH_B, "kas-1.0.0-aarch64-apple-darwin.tar.gz"));
        let pinned = install_sh_lookup(&sums, "kas-1.0.0-", target).expect("pinned");
        assert_eq!(pinned.1, "kas-1.0.0-aarch64-apple-darwin.tar.gz");
    }
}
