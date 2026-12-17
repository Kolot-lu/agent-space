//! Progress parser fixtures and argv selection.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::ProgressParsers;
use kas_domain::CommandProgress;
use kas_runtime::RunnerProgressParsers;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/progress")
        .join(name)
}

fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| (*s).to_owned()).collect()
}

fn feed_fixture(parser: &mut dyn kas_app::ProgressParser, name: &str) -> Vec<CommandProgress> {
    let text = std::fs::read_to_string(fixture(name)).expect("fixture readable");
    let mut updates = Vec::new();
    for line in text.lines() {
        if let Some(progress) = parser.feed(line) {
            updates.push(progress);
        }
    }
    updates
}

fn parser_for(fixture_name: &str) -> Box<dyn kas_app::ProgressParser> {
    let argv = match fixture_name {
        "cargo_test.txt" => argv(&["cargo", "test"]),
        "nextest.txt" => argv(&["cargo", "nextest", "run"]),
        "jest.txt" => argv(&["jest"]),
        "vitest.txt" => argv(&["vitest", "run"]),
        "playwright.txt" => argv(&["playwright", "test"]),
        "pytest.txt" => argv(&["pytest"]),
        "go_test.txt" => argv(&["go", "test", "./..."]),
        "cargo_build.txt" => argv(&["cargo", "build"]),
        other => panic!("unknown fixture {other}"),
    };
    RunnerProgressParsers::new()
        .for_argv(&argv)
        .expect("parser selected")
}

fn snapshot_fixture(name: &str) {
    let mut parser = parser_for(name);
    let updates = feed_fixture(parser.as_mut(), name);
    let snap_name = name.trim_end_matches(".txt");
    insta::assert_debug_snapshot!(snap_name, (updates.len(), updates.last().cloned(), updates));
}

fn probe(parts: &[&str], line: &str) -> Option<CommandProgress> {
    let mut parser = RunnerProgressParsers::new().for_argv(&argv(parts))?;
    parser.feed(line)
}

macro_rules! fixture_test {
    ($fn_name:ident, $file:literal) => {
        #[test]
        fn $fn_name() {
            snapshot_fixture($file);
        }
    };
}

fixture_test!(cargo_test_fixture, "cargo_test.txt");
fixture_test!(nextest_fixture, "nextest.txt");
fixture_test!(jest_fixture, "jest.txt");
fixture_test!(vitest_fixture, "vitest.txt");
fixture_test!(playwright_fixture, "playwright.txt");
fixture_test!(pytest_fixture, "pytest.txt");
fixture_test!(go_test_fixture, "go_test.txt");
fixture_test!(cargo_build_fixture, "cargo_build.txt");

#[test]
fn argv_selects_parser() {
    let selected: &[&[&str]] = &[
        &["cargo", "test"],
        &["cargo", "test", "-p", "demo"],
        &["/usr/bin/cargo", "test"],
        &["cargo", "nextest", "run"],
        &["nextest", "run"],
        &["jest"],
        &["npx", "jest"],
        &["pnpm", "exec", "jest"],
        &["vitest", "run"],
        &["npx", "vitest", "run"],
        &["yarn", "vitest"],
        &["playwright", "test"],
        &["npx", "playwright", "test"],
        &["pytest"],
        &["python", "-m", "pytest"],
        &["python3", "-m", "pytest", "-q"],
        &["pnpm", "exec", "pytest"],
        &["go", "test", "./..."],
        &["cargo", "build"],
        &["cargo", "check"],
        &["cargo", "clippy"],
    ];
    for parts in selected {
        assert!(
            RunnerProgressParsers::new()
                .for_argv(&argv(parts))
                .is_some(),
            "expected parser for {parts:?}"
        );
    }
    let rejected: &[&[&str]] = &[
        &["npm", "test"],
        &["bun", "test"],
        &["cargo", "run"],
        &["ls"],
        &[],
    ];
    for parts in rejected {
        assert!(
            RunnerProgressParsers::new()
                .for_argv(&argv(parts))
                .is_none(),
            "expected no parser for {parts:?}"
        );
    }
    // Distinguish runners via a probe line unique to each format.
    assert!(probe(&["cargo", "test"], "running 2 tests").is_some());
    assert!(
        probe(
            &["cargo", "nextest", "run"],
            "Starting 2 tests across 1 binary"
        )
        .is_some()
    );
    assert!(probe(&["jest"], "PASS src/demo.test.js").is_some());
    assert!(probe(&["vitest", "run"], "✓ src/demo.test.ts").is_some());
    assert!(probe(&["playwright", "test"], "Running 2 tests using 1 worker").is_some());
    assert!(probe(&["pytest"], "collected 2 items").is_some());
    assert!(probe(&["go", "test", "./..."], "--- PASS: TestDemo (0.00s)").is_some());
    assert!(probe(&["cargo", "build"], "   Compiling demo v0.1.0").is_some());
}
