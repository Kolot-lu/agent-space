//! Shared directory walk for onboarding detectors.

use crate::error::IndexError;
use std::fs;
use std::path::{Path, PathBuf};

/// Files larger than this are listed but never read.
pub(crate) const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_DEPTH: usize = 4;
const MAX_ENTRIES: usize = 20_000;

const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "vendor",
    ".venv",
];
const ALLOWED_HIDDEN: &[&str] = &[".cursor", ".github", ".claude", ".agents", ".vscode"];

/// One regular file found by [`walk_repo`].
pub(crate) struct FileHit {
    pub abs: PathBuf,
    pub rel: PathBuf,
    pub name: String,
    pub size: u64,
}

/// Files collected under `root`, plus whether the entry cap stopped the walk.
pub(crate) struct Scan {
    pub files: Vec<FileHit>,
    pub truncated: bool,
}

/// Walks `root` with the onboarding skip-list, depth cap and entry cap.
pub(crate) fn walk_repo(root: &Path) -> Result<Scan, IndexError> {
    let mut files = Vec::new();
    let mut entries = 0_usize;
    let mut truncated = false;
    walk_dir(root, root, 0, &mut files, &mut entries, &mut truncated)?;
    files.sort_by(|left, right| left.rel.cmp(&right.rel));
    Ok(Scan { files, truncated })
}

/// Reads a walked file when it is small enough and valid UTF-8.
pub(crate) fn read_hit(file: &FileHit) -> Result<Option<String>, IndexError> {
    read_text(&file.abs, file.size)
}

/// Reads a UTF-8 file unless it is over [`MAX_FILE_BYTES`] or not valid text.
pub(crate) fn read_text(path: &Path, size: u64) -> Result<Option<String>, IndexError> {
    if size > MAX_FILE_BYTES {
        return Ok(None);
    }
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == std::io::ErrorKind::InvalidData => Ok(None),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(IndexError::io(path, err)),
    }
}

/// Repo-relative path with `/` separators for format detectors.
pub(crate) fn rel_slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn walk_dir(
    root: &Path,
    dir: &Path,
    depth: usize,
    files: &mut Vec<FileHit>,
    entries: &mut usize,
    truncated: &mut bool,
) -> Result<(), IndexError> {
    if *truncated {
        return Ok(());
    }
    let mut children = read_children(dir)?;
    children.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
    for path in children {
        if *entries >= MAX_ENTRIES {
            *truncated = true;
            return Ok(());
        }
        *entries += 1;
        visit_child(root, &path, depth, files, entries, truncated)?;
        if *truncated {
            return Ok(());
        }
    }
    Ok(())
}

fn visit_child(
    root: &Path,
    path: &Path,
    depth: usize,
    files: &mut Vec<FileHit>,
    entries: &mut usize,
    truncated: &mut bool,
) -> Result<(), IndexError> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_owned();
    if meta.is_dir() {
        if should_skip_dir(&name) || depth + 1 > MAX_DEPTH {
            return Ok(());
        }
        return walk_dir(root, path, depth + 1, files, entries, truncated);
    }
    if !meta.is_file() {
        return Ok(());
    }
    let rel = path.strip_prefix(root).unwrap_or(path).to_path_buf();
    files.push(FileHit {
        abs: path.to_path_buf(),
        rel,
        name,
        size: meta.len(),
    });
    Ok(())
}

fn read_children(dir: &Path) -> Result<Vec<PathBuf>, IndexError> {
    let reader = fs::read_dir(dir).map_err(|err| IndexError::io(dir, err))?;
    let mut children = Vec::new();
    for entry in reader.flatten() {
        children.push(entry.path());
    }
    Ok(children)
}

fn should_skip_dir(name: &str) -> bool {
    if SKIP_DIRS.contains(&name) {
        return true;
    }
    name.starts_with('.') && !ALLOWED_HIDDEN.contains(&name)
}
