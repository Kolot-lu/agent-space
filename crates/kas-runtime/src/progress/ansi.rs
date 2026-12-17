//! Strip ANSI / CSI colour codes from runner output lines.

/// Removes CSI escape sequences (`ESC [ … letter`) from `line`.
#[must_use]
pub(crate) fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\u{1b}' {
            out.push(ch);
            continue;
        }
        match chars.peek().copied() {
            Some('[') => {
                chars.next();
                for next in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&next) {
                        break;
                    }
                }
            }
            Some(']') => {
                chars.next();
                while let Some(next) = chars.next() {
                    if next == '\u{7}' || (next == '\\' && chars.peek() == Some(&'\u{1b}')) {
                        break;
                    }
                }
            }
            Some(_) => {
                chars.next();
            }
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_colour_and_keeps_text() {
        let input = "\u{1b}[32mPASS\u{1b}[0m foo::bar";
        assert_eq!(strip_ansi(input), "PASS foo::bar");
    }
}
