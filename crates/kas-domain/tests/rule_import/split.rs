//! Split of list items, paragraphs, skips, title cuts and the candidate cap.

use super::fixture::SAMPLE;
use kas_domain::{RuleFileFormat, RuleScope, split_rules};
use std::fmt::Write as _;

#[test]
fn split_covers_markers_skips_and_keeps_item_bodies() {
    let found = split_rules(RuleFileFormat::AgentsMd, SAMPLE);
    let titles: Vec<&str> = found.iter().map(|item| item.title.as_str()).collect();
    assert!(
        titles
            .iter()
            .any(|title| title.contains("Intro paragraph that is long enough")),
        "{titles:?}"
    );
    assert!(titles.contains(&"Squash merges only"), "{titles:?}");
    assert!(
        titles
            .iter()
            .any(|title| title.starts_with("Star marker lists")),
        "{titles:?}"
    );
    assert!(
        titles
            .iter()
            .any(|title| title.starts_with("Plus marker lists")),
        "{titles:?}"
    );
    assert!(
        titles
            .iter()
            .any(|title| title.starts_with("Numbered marker lists")),
        "{titles:?}"
    );
    assert!(
        titles
            .iter()
            .any(|title| title.starts_with("Alternate numbered marker")),
        "{titles:?}"
    );
    assert!(
        titles
            .iter()
            .any(|title| title.starts_with("A second paragraph")),
        "{titles:?}"
    );
    assert!(!titles.contains(&"tiny"), "{titles:?}");
    assert!(!titles.contains(&"Short"), "{titles:?}");
    let squash = found
        .iter()
        .find(|item| item.title == "Squash merges only")
        .expect("squash");
    assert!(
        squash.body.contains("Nested note stays inside the parent"),
        "{}",
        squash.body
    );
    assert!(
        squash.body.contains("git merge --squash topic"),
        "{}",
        squash.body
    );
    assert_eq!(squash.tags, vec!["git-workflow".to_owned()]);
    assert!(squash.line > 1);
    let tests = found
        .iter()
        .find(|item| item.title.starts_with("Always run the crate tests"))
        .expect("tests");
    assert_eq!(tests.tags, vec!["tests".to_owned()]);
    assert!(
        found.iter().all(|item| item.scope == RuleScope::Project),
        "{found:?}"
    );
}

#[test]
fn split_skips_short_items_and_cuts_long_titles() {
    let long = format!(
        "- {} extra words that keep going past the title limit for sure",
        "word ".repeat(40)
    );
    let found = split_rules(RuleFileFormat::ClaudeMd, &long);
    assert_eq!(found.len(), 1);
    assert!(found[0].title.chars().count() <= 120, "{}", found[0].title);
    assert!(found[0].title.ends_with('…'), "{}", found[0].title);
    assert!(!found[0].title.contains("  "), "{}", found[0].title);
}

#[test]
fn split_caps_at_two_hundred_candidates() {
    let mut text = String::new();
    for index in 0..210 {
        let _ = writeln!(text, "- Keep candidate number {index} with extra words.");
    }
    let found = split_rules(RuleFileFormat::AgentsMd, &text);
    assert_eq!(found.len(), 200);
    assert!(found[0].title.contains("number 0"), "{}", found[0].title);
    assert!(
        found[199].title.contains("number 199"),
        "{}",
        found[199].title
    );
}
