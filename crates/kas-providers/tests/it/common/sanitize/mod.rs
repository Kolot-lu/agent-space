//! Scrub personal environment details out of recorded provider fixtures.
//!
//! Run rewrite via:
//! `cargo test -p kas-providers --test it rewrite_fixtures -- --ignored --nocapture`
#![allow(unused_imports)] // re-exports used by sanitize_fixtures; sibling modules only `mod common`
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod commands;
mod guard;
mod paths;

pub(crate) use guard::assert_fixtures_clean;
pub(crate) use paths::sanitize_text;

use commands::scrub_object_fields;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Rewrites every JSONL/JSON under `fixtures/{claude,cursor}/` in place.
pub(crate) fn rewrite_fixture_tree(fixtures_root: &Path) -> Vec<PathBuf> {
    let mut written = Vec::new();
    visit_provider_fixtures(fixtures_root, &["jsonl", "json"], |path| {
        if rewrite_fixture_file(&path) {
            written.push(path);
        }
    });
    written
}

/// Sanitizes one fixture file. Returns whether contents changed.
pub(crate) fn rewrite_fixture_file(path: &Path) -> bool {
    let Ok(original) = fs::read_to_string(path) else {
        return false;
    };
    let sanitized = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"))
    {
        sanitize_jsonl(&original)
    } else {
        match serde_json::from_str::<Value>(&original) {
            Ok(value) => format!("{}\n", pretty_json(&sanitize_value(value))),
            Err(_) => sanitize_text(&original),
        }
    };
    if sanitized == original {
        return false;
    }
    fs::write(path, sanitized).expect("write sanitized fixture");
    true
}

/// Sanitizes one JSON value (ACP / headless message body or wrapper).
pub(crate) fn sanitize_value(mut value: Value) -> Value {
    match &mut value {
        Value::Object(map) => {
            scrub_object_fields(map);
            for (_key, child) in map.iter_mut() {
                *child = sanitize_value(std::mem::take(child));
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                *item = sanitize_value(std::mem::take(item));
            }
        }
        Value::String(s) => {
            *s = sanitize_text(s);
        }
        _ => {}
    }
    value
}

fn sanitize_jsonl(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            out.push('\n');
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
            let cleaned = sanitize_value(value);
            out.push_str(&serde_json::to_string(&cleaned).expect("serialize"));
            out.push('\n');
        } else {
            out.push_str(&sanitize_text(line));
            out.push('\n');
        }
    }
    if !text.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    out
}

/// Walks `fixtures/{claude,cursor}/` and visits files whose extension is in `exts`.
pub(crate) fn visit_provider_fixtures(
    fixtures_root: &Path,
    exts: &[&str],
    mut visit: impl FnMut(PathBuf),
) {
    for provider in ["claude", "cursor"] {
        let dir = fixtures_root.join(provider);
        if !dir.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if has_extension(&path, exts) {
                visit(path);
            }
        }
    }
}

pub(crate) fn has_extension(path: &Path, exts: &[&str]) -> bool {
    path.extension()
        .is_some_and(|ext| exts.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted)))
}

fn pretty_json(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("pretty json")
}
