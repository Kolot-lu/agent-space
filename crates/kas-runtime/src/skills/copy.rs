//! Recursive copy and listing of skill folders, skipping `.git/`.

use kas_app::{AppError, AppResult};
use kas_domain::SkillName;
use std::fs;
use std::path::{Component, Path, PathBuf};

const LIST_CAP: usize = 200;
const FILE_CAP: u64 = 256 * 1024;

/// Copies `src` into `dst`, skipping `.git` directories and rejecting escaping names.
pub(super) fn copy_tree(src: &Path, dst: &Path) -> AppResult<()> {
    if dst.exists() {
        fs::remove_dir_all(dst).map_err(|err| runtime("remove previous skill copy", &err))?;
    }
    fs::create_dir_all(dst).map_err(|err| runtime("create skill dir", &err))?;
    copy_into(src, src, dst)
}

fn copy_into(root: &Path, src: &Path, dst: &Path) -> AppResult<()> {
    let entries = fs::read_dir(src).map_err(|err| runtime("read skill dir", &err))?;
    for entry in entries {
        let entry = entry.map_err(|err| runtime("read skill entry", &err))?;
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        reject_name(&name.to_string_lossy())?;
        let from = entry.path();
        let to = dst.join(&name);
        let meta = fs::symlink_metadata(&from).map_err(|err| runtime("stat skill entry", &err))?;
        if meta.file_type().is_symlink() {
            reject_symlink(root, &from)?;
        }
        if meta.is_dir() {
            fs::create_dir_all(&to).map_err(|err| runtime("create skill subdir", &err))?;
            copy_into(root, &from, &to)?;
        } else if meta.is_file() {
            fs::copy(&from, &to).map_err(|err| runtime("copy skill file", &err))?;
        }
    }
    Ok(())
}

/// Relative paths of files under `dir`, skipping `.git/` and oversized files.
pub(super) fn list_files(dir: &Path) -> AppResult<Vec<String>> {
    let mut files = Vec::new();
    for (rel, path) in walk_files(dir)? {
        let meta = fs::metadata(&path).map_err(|err| runtime("stat skill file", &err))?;
        if meta.len() <= FILE_CAP {
            files.push(rel);
        }
    }
    files.truncate(LIST_CAP);
    Ok(files)
}

/// Directory name of a skill folder, validated as a [`SkillName`].
pub(super) fn dir_skill_name(dir: &Path) -> AppResult<SkillName> {
    let name = dir
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| AppError::Validation("skill dir has no name".into()))?;
    reject_name(name)?;
    SkillName::new(name).map_err(AppError::from)
}

/// Relative path with `/` separators, for digest and listings.
pub(super) fn relative_slash(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for component in rel.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

pub(super) fn reject_name(name: &str) -> AppResult<()> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        return Err(AppError::Validation("skill path traversal rejected".into()));
    }
    Ok(())
}

fn reject_symlink(root: &Path, path: &Path) -> AppResult<()> {
    let target = fs::canonicalize(path).map_err(|err| runtime("resolve skill symlink", &err))?;
    let root = fs::canonicalize(root).map_err(|err| runtime("resolve skill root", &err))?;
    if target.starts_with(&root) {
        Ok(())
    } else {
        Err(AppError::Validation(
            "skill symlink escapes the folder".into(),
        ))
    }
}

pub(super) fn runtime(context: &str, err: &std::io::Error) -> AppError {
    AppError::Runtime(format!("{context}: {err}"))
}

/// Walks files under `dir` in stable relative-path order.
pub(super) fn walk_files(dir: &Path) -> AppResult<Vec<(String, PathBuf)>> {
    let mut files = Vec::new();
    collect_walk(dir, dir, &mut files)?;
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(files)
}

fn collect_walk(root: &Path, dir: &Path, files: &mut Vec<(String, PathBuf)>) -> AppResult<()> {
    let entries = fs::read_dir(dir).map_err(|err| runtime("walk skill dir", &err))?;
    for entry in entries {
        let entry = entry.map_err(|err| runtime("walk skill entry", &err))?;
        if entry.file_name() == ".git" {
            continue;
        }
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|err| runtime("stat skill walk", &err))?;
        if meta.is_dir() {
            collect_walk(root, &path, files)?;
        } else if meta.is_file()
            && let Some(rel) = relative_slash(root, &path)
        {
            files.push((rel, path));
        }
    }
    Ok(())
}
