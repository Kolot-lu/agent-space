//! Resolve a project-relative path without ever leaving the project root.

use kas_app::{AppError, AppResult, ResolvedPath};
use std::fs;
use std::path::{Component, Path, PathBuf};

const OUTSIDE: &str = "Path is outside the project";

/// Resolves `relative` under `root`, following links, and refuses anything that lands outside.
pub(crate) fn resolve(root: &Path, relative: &str) -> AppResult<ResolvedPath> {
    let lexical = lexical_join(root, relative)?;
    let real_root = fs::canonicalize(root)
        .map_err(|err| crate::transfer_files::io("open project root", root, &err))?;
    let real = fs::canonicalize(&lexical)
        .map_err(|err| crate::transfer_files::io("open", &lexical, &err))?;
    if !real.starts_with(&real_root) {
        return Err(AppError::Validation(OUTSIDE.into()));
    }
    let is_dir = fs::metadata(&real)
        .map_err(|err| crate::transfer_files::io("stat", &real, &err))?
        .is_dir();
    Ok(ResolvedPath { path: real, is_dir })
}

/// Joins without touching the disk; `..` may not climb above `root`, absolute paths are refused.
fn lexical_join(root: &Path, relative: &str) -> AppResult<PathBuf> {
    let mut path = root.to_path_buf();
    let mut depth = 0_usize;
    for part in Path::new(relative).components() {
        match part {
            Component::Normal(name) => {
                path.push(name);
                depth += 1;
            }
            Component::CurDir => {}
            Component::ParentDir if depth > 0 => {
                path.pop();
                depth -= 1;
            }
            _ => return Err(AppError::Validation(OUTSIDE.into())),
        }
    }
    Ok(path)
}
