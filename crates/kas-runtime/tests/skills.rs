//! Skill import, digest, git clone, materialize and path-name checks.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::SkillFiles;
use kas_domain::{SkillName, SkillSource};
use kas_runtime::FsSkillFiles;
use kas_runtime::testing::init_git_repo;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

#[tokio::test]
async fn import_folder_reads_name_description_and_digest() {
    let root = tempdir().expect("root");
    let src = root.path().join("src");
    write_skill(&src, "nsh", "Build nsh apps", "one");
    let dest = root.path().join("lib");
    let imported = import_from(&src, &dest, "nsh").await.expect("import");
    assert_eq!(imported.name.as_str(), "nsh");
    assert_eq!(imported.description, "Build nsh apps");
    assert_ne!(imported.digest, "");
    let again = import_from(&src, &dest, "nsh").await.expect("again");
    assert_eq!(again.digest, imported.digest);
    write_skill(&src, "nsh", "Build nsh apps", "two");
    let changed = import_from(&src, &dest, "nsh").await.expect("changed");
    assert_ne!(changed.digest, imported.digest);
}

#[tokio::test]
async fn missing_front_matter_is_rejected() {
    let err = reject_md("no front matter\n").await;
    assert!(err.to_string().contains("SKILL.md") || err.to_string().contains("---"));
}

#[tokio::test]
async fn git_import_from_local_bare_repo() {
    let prepared = git_skill_repo("From git", "body");
    let bare = clone_bare(prepared.root.path(), &prepared.work);
    let imported = import_source(
        SkillSource::Git {
            url: bare.to_string_lossy().into_owned(),
            rev: None,
        },
        &prepared.root.path().join("lib"),
        "git-skill",
    )
    .await
    .expect("git import");
    assert_eq!(imported.name.as_str(), "git-skill");
    assert_eq!(imported.description, "From git");
}

#[tokio::test]
async fn git_import_fetches_a_non_tip_rev() {
    let prepared = git_skill_repo("From git", "tagged");
    run(&prepared.work, &["git", "tag", "v1"]);
    write_skill(&prepared.work, "git-skill", "Tip", "tip");
    commit_skill(&prepared.work, "tip");
    let bare = clone_bare(prepared.root.path(), &prepared.work);
    let imported = import_source(
        SkillSource::Git {
            url: format!("file://{}", bare.display()),
            rev: Some("v1".into()),
        },
        &prepared.root.path().join("lib"),
        "git-skill",
    )
    .await
    .expect("rev import");
    assert_eq!(imported.description, "From git");
}

#[tokio::test]
async fn mismatched_name_leaves_existing_skill_intact() {
    let root = tempdir().expect("root");
    let lib = root.path().join("lib");
    let bar = root.path().join("bar-src");
    write_skill(&bar, "bar", "Keep me", "keep");
    import_from(&bar, &lib, "bar").await.expect("bar");
    let foo = root.path().join("foo-src");
    write_skill(&foo, "bar", "Wrong name", "overwrite");
    let err = import_from(&foo, &lib, "foo").await.expect_err("mismatch");
    assert!(err.to_string().contains("does not match"));
    assert_eq!(
        fs::read_to_string(lib.join("bar").join("note.txt")).expect("bar note"),
        "keep"
    );
    assert!(!lib.join("foo").exists());
}

#[tokio::test]
async fn git_rev_starting_with_dash_is_rejected() {
    let root = tempdir().expect("root");
    let err = import_source(
        SkillSource::Git {
            url: "file:///tmp/missing.git".into(),
            rev: Some("-evil".into()),
        },
        &root.path().join("lib"),
        "git-skill",
    )
    .await
    .expect_err("rev");
    assert!(err.to_string().contains("rev"));
}

#[tokio::test]
async fn materialize_writes_exclude_once_and_drops_stale() {
    let root = tempdir().expect("root");
    let lib = root.path().join("lib");
    write_skill(&lib.join("alpha"), "alpha", "A", "a");
    write_skill(&lib.join("beta"), "beta", "B", "b");
    let work = root.path().join("wt");
    init_git_repo(&work);
    let files = FsSkillFiles::new();
    let alpha = SkillName::new("alpha").expect("name");
    let beta = SkillName::new("beta").expect("name");
    place(
        &files,
        &lib.join("alpha"),
        &work,
        std::slice::from_ref(&alpha),
    )
    .await;
    let both = [alpha.clone(), beta.clone()];
    place(&files, &lib.join("beta"), &work, &both).await;
    place(&files, &lib.join("beta"), &work, &both).await;
    assert!(work.join(".claude/skills/alpha/SKILL.md").is_file());
    assert!(work.join(".claude/skills/beta/SKILL.md").is_file());
    let exclude = fs::read_to_string(work.join(".git/info/exclude")).expect("exclude");
    assert_eq!(
        exclude
            .lines()
            .filter(|line| *line == ".claude/skills/alpha")
            .count(),
        1
    );
    place(
        &files,
        &lib.join("beta"),
        &work,
        std::slice::from_ref(&beta),
    )
    .await;
    assert!(!work.join(".claude/skills/alpha").exists());
    assert!(work.join(".claude/skills/beta/SKILL.md").is_file());
}

#[tokio::test]
async fn path_traversal_in_skill_name_is_rejected() {
    let err = reject_md("---\nname: ../escape\ndescription: bad\n---\nbody\n").await;
    assert!(
        err.to_string().contains("skill_name")
            || err.to_string().contains("traversal")
            || err.to_string().contains("must match")
    );
}

async fn place(files: &FsSkillFiles, skill: &Path, work: &Path, keep: &[SkillName]) {
    files
        .materialize(skill, work, ".claude/skills", keep)
        .await
        .expect("materialize");
}

async fn reject_md(md: &str) -> kas_app::AppError {
    let root = tempdir().expect("root");
    let src = root.path().join("src");
    fs::create_dir_all(&src).expect("mkdir");
    fs::write(src.join("SKILL.md"), md).expect("write");
    import_from(&src, &root.path().join("lib"), "nsh")
        .await
        .expect_err("reject")
}

async fn import_from(
    src: &Path,
    dest: &Path,
    expected: &str,
) -> Result<kas_app::ports::ImportedSkill, kas_app::AppError> {
    import_source(
        SkillSource::Folder {
            path: src.to_string_lossy().into_owned(),
        },
        dest,
        expected,
    )
    .await
}

async fn import_source(
    source: SkillSource,
    dest: &Path,
    expected: &str,
) -> Result<kas_app::ports::ImportedSkill, kas_app::AppError> {
    FsSkillFiles::new()
        .import(&source, dest, &SkillName::new(expected).expect("expected"))
        .await
}

struct GitSkillRepo {
    root: tempfile::TempDir,
    work: std::path::PathBuf,
}

fn git_skill_repo(description: &str, note: &str) -> GitSkillRepo {
    let root = tempdir().expect("root");
    let work = root.path().join("work");
    init_git_repo(&work);
    write_skill(&work, "git-skill", description, note);
    commit_skill(&work, "skill");
    GitSkillRepo { root, work }
}

fn commit_skill(work: &Path, message: &str) {
    run(work, &["git", "add", "SKILL.md", "note.txt"]);
    run(work, &["git", "commit", "-m", message]);
}

fn clone_bare(root: &Path, work: &Path) -> std::path::PathBuf {
    let bare = root.join("bare.git");
    run(
        root,
        &[
            "git",
            "clone",
            "--bare",
            work.to_str().expect("utf8"),
            bare.to_str().expect("utf8"),
        ],
    );
    bare
}

fn write_skill(dir: &Path, name: &str, description: &str, note: &str) {
    fs::create_dir_all(dir).expect("mkdir");
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {description}\n---\n# {name}\n"),
    )
    .expect("skill");
    fs::write(dir.join("note.txt"), note).expect("note");
}

fn run(cwd: &Path, args: &[&str]) {
    let out = Command::new(args[0])
        .args(&args[1..])
        .current_dir(cwd)
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
