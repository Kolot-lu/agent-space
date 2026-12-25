//! Onboarding detector fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_domain::RuleFileFormat;
use kas_index::{CommandKind, StackKind, detect_repo};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/detect")
        .join(name)
}

fn temp_dir(label: &str) -> PathBuf {
    let n = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("kas-detect-{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(path, contents).expect("write");
}

fn git_of(findings: &kas_index::RepoFindings) -> &kas_index::GitInfo {
    findings.git.as_ref().expect("git")
}

#[test]
fn detects_rust_node_and_python_stack() {
    let findings = detect_repo(&fixture("stack")).expect("detect");
    let kinds: Vec<_> = findings.stack.iter().map(|item| item.kind).collect();
    assert!(kinds.contains(&StackKind::Rust));
    assert!(kinds.contains(&StackKind::Node));
    assert!(kinds.contains(&StackKind::Python));
    let web = findings
        .stack
        .iter()
        .find(|item| item.kind == StackKind::Node)
        .expect("node");
    assert_eq!(web.name.as_deref(), Some("web"));
    assert!(
        findings
            .commands
            .iter()
            .any(|cmd| cmd.command == "pnpm run test")
    );
    assert!(
        findings
            .commands
            .iter()
            .any(|cmd| cmd.command == "cargo test")
    );
    assert!(findings.commands.iter().any(|cmd| cmd.command == "pytest"));
}

#[test]
fn detects_rule_files_of_all_formats() {
    let findings = detect_repo(&fixture("rules")).expect("detect");
    let formats: Vec<_> = findings
        .rule_files
        .iter()
        .map(|file| (file.path.to_string_lossy().replace('\\', "/"), file.format))
        .collect();
    assert!(formats.contains(&("AGENTS.md".into(), Some(RuleFileFormat::AgentsMd))));
    assert!(formats.contains(&("CLAUDE.md".into(), Some(RuleFileFormat::ClaudeMd))));
    assert!(formats.contains(&(
        ".cursor/rules/style.mdc".into(),
        Some(RuleFileFormat::CursorMdc)
    )));
    assert!(formats.contains(&(".github/copilot-instructions.md".into(), None)));
}

#[test]
fn env_files_keep_keys_and_never_values() {
    let root = temp_dir("env");
    write(
        &root.join(".env"),
        "DATABASE_URL=postgres://fake\nAPI_TOKEN=fake-token-value\n# comment\n",
    );
    write(
        &root.join(".env.test"),
        "DATABASE_URL=postgres://fake-test\n",
    );
    write(
        &root.join(".env.example"),
        "DATABASE_URL=postgres://fake-example\nAPI_TOKEN=\n",
    );
    let findings = detect_repo(&root).expect("detect");
    assert_eq!(findings.env_files.len(), 3);
    let default = findings
        .env_files
        .iter()
        .find(|file| file.path.ends_with(".env"))
        .expect("default");
    assert_eq!(default.env, "default");
    assert!(!default.example);
    assert!(default.keys.contains(&"DATABASE_URL".into()));
    assert!(default.keys.contains(&"API_TOKEN".into()));
    let test = findings
        .env_files
        .iter()
        .find(|file| file.path.ends_with(".env.test"))
        .expect("test");
    assert_eq!(test.env, "test");
    let example = findings
        .env_files
        .iter()
        .find(|file| file.path.ends_with(".env.example"))
        .expect("example");
    assert!(example.example);
    assert_eq!(example.env, "default");
    let debug = format!("{findings:?}");
    assert!(!debug.contains("postgres://fake"));
    assert!(!debug.contains("fake-token-value"));
    assert!(!debug.contains("postgres://fake-test"));
    assert!(!debug.contains("postgres://fake-example"));
}

#[test]
fn default_local_test_and_example_env_files_are_all_found() {
    let root = temp_dir("env-four");
    write(
        &root.join(".env"),
        "SHARED_KEY=fake-a\nDEFAULT_ONLY=fake-b\n",
    );
    write(
        &root.join(".env.local"),
        "SHARED_KEY=fake-c\nLOCAL_ONLY=fake-d\n",
    );
    write(
        &root.join(".env.test"),
        "SHARED_KEY=fake-e\nTEST_ONLY=fake-f\n",
    );
    write(&root.join(".env.example"), "SHARED_KEY=\nDEFAULT_ONLY=\n");
    write(&root.join("env.test"), "NOT_AN_ENV_FILE=fake-g\n");
    let findings = detect_repo(&root).expect("detect");
    let found: Vec<(String, &str, bool, usize)> = findings
        .env_files
        .iter()
        .map(|file| {
            let path = file.path.to_string_lossy().into_owned();
            (path, file.env.as_str(), file.example, file.keys.len())
        })
        .collect();
    assert_eq!(
        found,
        [
            (".env".to_owned(), "default", false, 2),
            (".env.example".to_owned(), "default", true, 2),
            (".env.local".to_owned(), "local", false, 2),
            (".env.test".to_owned(), "test", false, 2),
        ]
    );
}

#[test]
fn detects_mcp_configs_from_two_places() {
    let root = temp_dir("mcp");
    write(
        &root.join(".mcp.json"),
        "{\"mcpServers\":{\"docs\":{},\"search\":{}}}",
    );
    write(
        &root.join(".cursor/mcp.json"),
        "{\"mcpServers\":{\"browser\":{}}}",
    );
    write(
        &root.join(".vscode/mcp.json"),
        "{\"servers\":{\"lint\":{}}}",
    );
    let findings = detect_repo(&root).expect("detect");
    assert_eq!(findings.mcp_configs.len(), 3);
    let root = findings
        .mcp_configs
        .iter()
        .find(|cfg| cfg.path.ends_with(".mcp.json") && cfg.path.components().count() == 1)
        .expect("root mcp");
    assert_eq!(root.servers, vec!["docs".to_string(), "search".to_string()]);
    let cursor = findings
        .mcp_configs
        .iter()
        .find(|cfg| {
            cfg.path.ends_with("mcp.json") && cfg.path.to_string_lossy().contains(".cursor")
        })
        .expect("cursor");
    assert_eq!(cursor.servers, vec!["browser".to_string()]);
}

#[test]
fn detects_skills_with_front_matter() {
    let findings = detect_repo(&fixture("skills")).expect("detect");
    assert_eq!(findings.skills.len(), 3);
    let review = findings
        .skills
        .iter()
        .find(|skill| skill.name.as_deref() == Some("review"))
        .expect("review");
    assert_eq!(review.description.as_deref(), Some("Review a change set"));
}

#[test]
fn plan_file_is_kept_and_readme_is_not() {
    let findings = detect_repo(&fixture("plans")).expect("detect");
    assert_eq!(findings.plan_files.len(), 1);
    assert!(findings.plan_files[0].path.ends_with("ROADMAP.md"));
    assert!(findings.plan_files[0].score >= 40);
    assert!(findings.plan_files[0].checkboxes >= 1);
}

#[test]
fn makefile_and_package_json_commands() {
    let findings = detect_repo(&fixture("commands")).expect("detect");
    let commands: Vec<_> = findings
        .commands
        .iter()
        .map(|cmd| cmd.command.as_str())
        .collect();
    assert!(commands.contains(&"make test"));
    assert!(commands.contains(&"make lint"));
    assert!(commands.contains(&"make check"));
    assert!(commands.contains(&"npm run test"));
    assert!(commands.contains(&"npm run lint"));
    assert!(
        findings
            .commands
            .iter()
            .any(|cmd| cmd.kind == CommandKind::Test)
    );
}

#[test]
fn git_remote_credentials_are_stripped() {
    let root = temp_dir("git");
    write(&root.join("README.md"), "repo\n");
    write(&root.join(".git/HEAD"), "ref: refs/heads/main\n");
    write(
        &root.join(".git/config"),
        "[remote \"origin\"]\n\turl = https://user:secret@example.test/org/repo.git\n",
    );
    let findings = detect_repo(&root).expect("detect");
    let git = git_of(&findings);
    assert_eq!(git.default_branch.as_deref(), Some("main"));
    assert_eq!(
        git.remotes,
        vec![("origin".into(), "https://example.test/org/repo.git".into())]
    );
    let debug = format!("{findings:?}");
    assert!(!debug.contains("user:secret"));
}

#[test]
fn worktree_git_file_is_followed() {
    let root = temp_dir("worktree");
    write(&root.join(".git"), "gitdir: git-meta\n");
    write(&root.join("git-meta/HEAD"), "ref: refs/heads/feature\n");
    write(
        &root.join("git-meta/config"),
        "[remote \"origin\"]\n\turl = https://example.test/org/repo.git\n",
    );
    let findings = detect_repo(&root).expect("detect");
    let git = git_of(&findings);
    assert_eq!(git.default_branch.as_deref(), Some("feature"));
    assert_eq!(git.remotes[0].1, "https://example.test/org/repo.git");
}

#[test]
fn depth_and_skip_list_are_respected() {
    let root = temp_dir("depth");
    write(&root.join("Cargo.toml"), "[package]\nname = \"ok\"\n");
    write(
        &root.join("a/b/c/d/e/Cargo.toml"),
        "[package]\nname = \"deep\"\n",
    );
    write(
        &root.join("node_modules/pkg/package.json"),
        "{\"name\":\"hidden\"}",
    );
    write(&root.join(".hidden/package.json"), "{\"name\":\"dot\"}");
    write(
        &root.join(".cursor/mcp.json"),
        "{\"mcpServers\":{\"ok\":{}}}",
    );
    let findings = detect_repo(&root).expect("detect");
    let names: Vec<_> = findings
        .stack
        .iter()
        .filter_map(|item| item.name.clone())
        .collect();
    assert!(names.contains(&"ok".into()));
    assert!(!names.contains(&"deep".into()));
    assert!(!names.contains(&"hidden".into()));
    assert!(!names.contains(&"dot".into()));
    assert_eq!(findings.mcp_configs.len(), 1);
}

#[test]
fn files_over_one_mib_are_not_read() {
    let root = temp_dir("huge");
    let mut huge = String::from("DATABASE_URL=postgres://fake-huge\n");
    huge.push_str(&"X".repeat(1024 * 1024));
    write(&root.join(".env"), &huge);
    write(&root.join(".env.test"), "KEEP=yes\n");
    let findings = detect_repo(&root).expect("detect");
    assert_eq!(findings.env_files.len(), 1);
    assert!(findings.env_files[0].path.ends_with(".env.test"));
    let debug = format!("{findings:?}");
    assert!(!debug.contains("postgres://fake-huge"));
}
