//! Copy a library skill into a worktree and keep `.git/info/exclude` in sync.

use super::copy::{copy_tree, dir_skill_name, reject_name, runtime};
use crate::git::exclude::add_exclude;
use kas_app::{AppError, AppResult};
use kas_domain::SkillName;
use std::fs;
use std::path::{Component, Path};

/// Copies `skill_dir` into the worktree and drops stale copies.
pub(super) fn materialize_skill(
    skill_dir: &Path,
    worktree: &Path,
    provider_dir: &str,
    keep: &[SkillName],
) -> AppResult<()> {
    reject_provider_dir(provider_dir)?;
    let name = dir_skill_name(skill_dir)?;
    let dest_root = worktree.join(provider_dir);
    fs::create_dir_all(&dest_root).map_err(|err| runtime("create provider skills dir", &err))?;
    copy_tree(skill_dir, &dest_root.join(name.as_str()))?;
    add_exclude(worktree, &format!("{provider_dir}/{name}"))?;
    drop_stale(&dest_root, keep, name.as_str())
}

fn drop_stale(dest_root: &Path, keep: &[SkillName], current: &str) -> AppResult<()> {
    let entries = match fs::read_dir(dest_root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(runtime("list materialized skills", &err)),
    };
    for entry in entries {
        let entry = entry.map_err(|err| runtime("list materialized skill", &err))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name == current || keep.iter().any(|item| item.as_str() == name) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(&path).map_err(|err| runtime("remove stale skill", &err))?;
        }
    }
    Ok(())
}

fn reject_provider_dir(provider_dir: &str) -> AppResult<()> {
    if provider_dir.is_empty() {
        return Err(AppError::Validation("provider skills dir is empty".into()));
    }
    for part in Path::new(provider_dir).components() {
        match part {
            Component::Normal(name) => reject_name(&name.to_string_lossy())?,
            Component::CurDir => {}
            _ => {
                return Err(AppError::Validation(
                    "provider skills dir must be relative".into(),
                ));
            }
        }
    }
    Ok(())
}

/// Removes a skill library folder when it exists.
pub(super) fn remove_dir(dir: &Path) -> AppResult<()> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(runtime("remove skill dir", &err)),
    }
}
