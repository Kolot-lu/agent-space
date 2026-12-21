//! Import a folder or a shallow git clone into a library root.

use super::copy::{copy_tree, runtime};
use super::digest::folder_digest;
use super::front::parse_skill_md;
use crate::git::cmd::git;
use kas_app::ports::ImportedSkill;
use kas_app::{AppError, AppResult};
use kas_domain::{SkillName, SkillSource};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SKILL_MD: &str = "SKILL.md";
const BODY_CAP: usize = 256 * 1024;

/// Copies or clones `source` into `<dest_root>/<expected>/` after the name matches.
pub(super) async fn import_source(
    source: &SkillSource,
    dest_root: &Path,
    expected: &SkillName,
) -> AppResult<ImportedSkill> {
    fs::create_dir_all(dest_root).map_err(|err| runtime("create skill library", &err))?;
    match source {
        SkillSource::Folder { path } | SkillSource::Repo { path } => {
            import_folder(Path::new(path), dest_root, expected)
        }
        SkillSource::Git { url, rev } => import_git(url, rev.as_deref(), dest_root, expected).await,
    }
}

fn import_folder(src: &Path, dest_root: &Path, expected: &SkillName) -> AppResult<ImportedSkill> {
    if !src.is_dir() {
        return Err(AppError::Validation(
            "skill source folder is missing".into(),
        ));
    }
    finish_import(src, dest_root, expected)
}

async fn import_git(
    url: &str,
    rev: Option<&str>,
    dest_root: &Path,
    expected: &SkillName,
) -> AppResult<ImportedSkill> {
    reject_git_args(url, rev)?;
    let tmp = temp_dir(dest_root, "clone");
    if let Err(err) = fetch_skill(url, rev, dest_root, &tmp).await {
        let _ = fs::remove_dir_all(&tmp);
        return Err(err);
    }
    let imported = finish_import(&tmp, dest_root, expected);
    let _ = fs::remove_dir_all(&tmp);
    imported
}

fn reject_git_args(url: &str, rev: Option<&str>) -> AppResult<()> {
    if url.is_empty() {
        return Err(AppError::Validation("git skill url is empty".into()));
    }
    if rev.is_some_and(|value| value.starts_with('-')) {
        return Err(AppError::Validation(
            "git skill rev must not start with '-'".into(),
        ));
    }
    Ok(())
}

async fn fetch_skill(url: &str, rev: Option<&str>, dest_root: &Path, tmp: &Path) -> AppResult<()> {
    if let Some(rev) = rev {
        fs::create_dir_all(tmp).map_err(|err| runtime("create git skill temp", &err))?;
        git(tmp, &["init", "--quiet"])
            .await
            .map_err(AppError::from)?;
        git(tmp, &["fetch", "--depth", "1", "--quiet", "--", url, rev])
            .await
            .map_err(AppError::from)?;
        git(tmp, &["checkout", "--quiet", "FETCH_HEAD"])
            .await
            .map_err(AppError::from)?;
        return Ok(());
    }
    let tmp_str = tmp.to_string_lossy().into_owned();
    git(
        dest_root,
        &["clone", "--depth", "1", "--quiet", "--", url, &tmp_str],
    )
    .await
    .map_err(AppError::from)?;
    Ok(())
}

fn finish_import(src: &Path, dest_root: &Path, expected: &SkillName) -> AppResult<ImportedSkill> {
    let staging = temp_dir(dest_root, "import");
    let placed = stage_and_place(src, dest_root, expected, &staging);
    let _ = fs::remove_dir_all(&staging);
    placed
}

fn stage_and_place(
    src: &Path,
    dest_root: &Path,
    expected: &SkillName,
    staging: &Path,
) -> AppResult<ImportedSkill> {
    copy_tree(src, staging)?;
    let text = read_skill_md(staging)?;
    let front = parse_skill_md(&text)?;
    if front.name != *expected {
        return Err(AppError::Validation(
            "SKILL.md name does not match the skill name".into(),
        ));
    }
    let dir = dest_root.join(expected.as_str());
    copy_tree(staging, &dir)?;
    Ok(ImportedSkill {
        name: expected.clone(),
        description: front.description,
        digest: folder_digest(&dir)?,
        dir,
    })
}

pub(super) fn read_skill_md(dir: &Path) -> AppResult<String> {
    let path = dir.join(SKILL_MD);
    let bytes = fs::read(&path).map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            AppError::Validation("skill folder has no SKILL.md".into())
        } else {
            runtime("read SKILL.md", &err)
        }
    })?;
    if bytes.len() > BODY_CAP {
        return Err(AppError::Validation("SKILL.md is too large".into()));
    }
    String::from_utf8(bytes).map_err(|_| AppError::Validation("SKILL.md is not UTF-8".into()))
}

fn temp_dir(dest_root: &Path, kind: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    dest_root.join(format!(".{kind}-{nanos}"))
}
