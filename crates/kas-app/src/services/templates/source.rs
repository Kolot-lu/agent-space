//! Reading a template from a file or a git repository.

use super::format::{TEMPLATE_EXTENSION, TEMPLATE_FILE_NAME, TEMPLATE_MAX_BYTES, TemplateDoc};
use super::placeholder::safe_relative;
use crate::ports::RepoCloner;
use crate::{AppError, AppResult};
use std::path::{Path, PathBuf};

/// Reads and validates one template file.
///
/// # Errors
/// [`AppError::Validation`] for a missing, oversized or malformed file.
pub(super) fn read_file(path: &Path) -> AppResult<TemplateDoc> {
    let meta = std::fs::metadata(path)
        .map_err(|err| AppError::Validation(format!("Cannot read {}: {err}", path.display())))?;
    if !meta.is_file() {
        return Err(AppError::Validation(format!(
            "{} is not a file",
            path.display()
        )));
    }
    if meta.len() > TEMPLATE_MAX_BYTES {
        return Err(AppError::Validation(
            "Template file is larger than 8 MB".to_owned(),
        ));
    }
    let bytes = std::fs::read(path)
        .map_err(|err| AppError::Validation(format!("Cannot read {}: {err}", path.display())))?;
    TemplateDoc::parse(&bytes)
}

/// Temp folder that is removed when dropped.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Clones `url` into a temp folder, reads `template.kastemplate` from the root or from
/// `sub_path`, and removes the folder again.
///
/// # Errors
/// Clone failures, an unsafe sub-path, or a missing or malformed template file.
pub(super) async fn read_git(
    cloner: &dyn RepoCloner,
    scratch: PathBuf,
    url: &str,
    sub_path: Option<&str>,
) -> AppResult<TemplateDoc> {
    let sub = sub_path.map(str::trim).filter(|path| !path.is_empty());
    if let Some(path) = sub
        && !safe_relative(path.trim_end_matches('/'))
    {
        return Err(AppError::Validation(format!(
            "`{path}` is not a folder inside the repository"
        )));
    }
    let temp = TempDir(scratch);
    cloner.clone_repo(url, &temp.0).await?;
    let mut file = temp.0.clone();
    if let Some(path) = sub {
        file.push(path.trim_end_matches('/'));
    }
    if file.is_dir() {
        file.push(TEMPLATE_FILE_NAME);
    }
    if !file.starts_with(&temp.0)
        || file.extension().and_then(|ext| ext.to_str()) != Some(TEMPLATE_EXTENSION)
        || !file.is_file()
    {
        return Err(AppError::Validation(format!(
            "The repository has no {TEMPLATE_FILE_NAME}{}",
            sub.map_or_else(String::new, |path| format!(" in `{path}`"))
        )));
    }
    read_file(&file)
}
