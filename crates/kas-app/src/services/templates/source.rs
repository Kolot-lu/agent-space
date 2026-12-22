//! Reading a template from a file or a git repository.

use super::format::{TEMPLATE_EXTENSION, TEMPLATE_FILE_NAME, TEMPLATE_MAX_BYTES, TemplateDoc};
use super::placeholder::safe_relative;
use crate::ports::RepoCloner;
use crate::{AppError, AppResult};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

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

/// A new, empty scratch folder that is removed when dropped.
pub(super) struct Scratch(PathBuf);

impl Scratch {
    /// Creates `kas-template-<pid>-<n>` in the temp folder. `create_dir` fails when the
    /// name is taken, so the folder is never shared with another process or call.
    ///
    /// # Errors
    /// [`AppError::Runtime`] when no folder can be created.
    pub(super) fn new() -> AppResult<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir();
        let mut last = None;
        for _ in 0..16 {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = base.join(format!("{SCRATCH_PREFIX}{}-{n}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => last = Some(err),
                Err(err) => return Err(create_failed(&err)),
            }
        }
        Err(last.map_or_else(
            || AppError::Runtime("create scratch folder failed".to_owned()),
            |err| create_failed(&err),
        ))
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn create_failed(err: &std::io::Error) -> AppError {
    AppError::Runtime(format!("create scratch folder: {err}"))
}

/// Start of every scratch folder name; the process id follows.
const SCRATCH_PREFIX: &str = "kas-template-";

/// Clones `url` into a temp folder, reads `template.kastemplate` from the root or from
/// `sub_path`, and removes the folder again.
///
/// # Errors
/// Clone failures, an unsafe sub-path, or a missing or malformed template file.
pub(super) async fn read_git(
    cloner: &dyn RepoCloner,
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
    let temp = Scratch::new()?;
    let root = temp.path();
    cloner.clone_repo(url, root).await?;
    let mut file = root.to_path_buf();
    if let Some(path) = sub {
        file.push(path.trim_end_matches('/'));
    }
    if file.is_dir() {
        file.push(TEMPLATE_FILE_NAME);
    }
    if !file.starts_with(root)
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
