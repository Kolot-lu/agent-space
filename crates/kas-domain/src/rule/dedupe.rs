//! Keys that tell whether an imported rule is already known. Pure, no I/O.

use super::RuleScope;

/// Lowercase letters and digits of `text`, every other run of characters collapsed to one space.
///
/// Markdown marks, punctuation and spacing differences give the same key.
#[must_use]
pub fn rule_text_key(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.extend(ch.to_lowercase());
        } else {
            gap = true;
        }
    }
    out
}

/// Same scope and same normalised title and body: the same rule.
#[must_use]
pub fn rule_dedupe_key(title: &str, body: &str, scope: &RuleScope) -> String {
    format!("{scope}\n{}\n{}", rule_text_key(title), rule_text_key(body))
}

/// Same scope and same normalised title: a rule whose text may have changed.
#[must_use]
pub fn rule_title_key(title: &str, scope: &RuleScope) -> String {
    format!("{scope}\n{}", rule_text_key(title))
}

#[cfg(test)]
mod tests {
    use super::{rule_dedupe_key, rule_text_key, rule_title_key};
    use crate::{RoleName, RuleScope};

    #[test]
    fn markdown_case_and_spacing_do_not_change_the_key() {
        assert_eq!(
            rule_text_key("**Keep**  tests  green, always!"),
            rule_text_key("keep tests green always")
        );
        assert_eq!(rule_text_key("  `cargo test` -p x "), "cargo test p x");
        assert_eq!(rule_text_key("Тесты — зелёные"), "тесты зелёные");
    }

    #[test]
    fn scope_and_body_are_part_of_the_key() {
        let role = RuleScope::Role(RoleName::new("core").expect("role"));
        let a = rule_dedupe_key("Title", "Body one", &RuleScope::Project);
        assert_eq!(
            a,
            rule_dedupe_key("title", "body one.", &RuleScope::Project)
        );
        assert_ne!(a, rule_dedupe_key("Title", "Body one", &role));
        assert_ne!(a, rule_dedupe_key("Title", "Body two", &RuleScope::Project));
        assert_eq!(
            rule_title_key("Title", &RuleScope::Project),
            rule_title_key("title!", &RuleScope::Project)
        );
    }
}
