//! Filesystem [`EnvFiles`] over a repository working tree.

use crate::git::{GitRepoFiles, resolve_under};
use kas_app::ports::{EnvFile, EnvFiles, ParsedEnv, RepoFiles};
use kas_app::{AppError, AppResult};
use kas_domain::{is_env_file_name, is_example_env_file};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const SKIP_DIRS: [&str; 4] = ["node_modules", "target", ".git", "vendor"];

/// Discovers, reads and deletes `.env*` files in a repo root and first-level folders.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsEnvFiles;

impl FsEnvFiles {
    /// Creates a filesystem adapter.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl EnvFiles for FsEnvFiles {
    async fn find(&self, repo_root: &Path) -> AppResult<Vec<EnvFile>> {
        let tracked = tracked_paths(repo_root).await;
        let mut found = Vec::new();
        collect_env_files(repo_root, Path::new(""), &tracked, &mut found).await?;
        let mut dirs = tokio::fs::read_dir(repo_root)
            .await
            .map_err(|err| runtime_io("read repo root", &err))?;
        while let Some(entry) = dirs
            .next_entry()
            .await
            .map_err(|err| runtime_io("read repo root", &err))?
        {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if SKIP_DIRS.contains(&name) {
                continue;
            }
            let kind = entry
                .file_type()
                .await
                .map_err(|err| runtime_io("stat repo entry", &err))?;
            if kind.is_dir() {
                collect_env_files(repo_root, Path::new(name), &tracked, &mut found).await?;
            }
        }
        found.sort_by(|left, right| left.relative.cmp(&right.relative));
        Ok(found)
    }

    async fn read(&self, repo_root: &Path, relative: &Path) -> AppResult<ParsedEnv> {
        let full = existing_under(repo_root, relative).await?;
        let text = tokio::fs::read_to_string(&full)
            .await
            .map_err(|err| runtime_io("read env file", &err))?;
        Ok(ParsedEnv::from_dotenv(&text))
    }

    async fn delete(&self, repo_root: &Path, relative: &Path) -> AppResult<()> {
        let rel = relative_key(relative)?;
        let full = existing_under(repo_root, relative).await?;
        if tracked_paths(repo_root).await.contains(&rel) {
            return Err(AppError::Validation(
                "tracked env files cannot be deleted".into(),
            ));
        }
        tokio::fs::remove_file(&full)
            .await
            .map_err(|err| runtime_io("delete env file", &err))
    }
}

async fn collect_env_files(
    repo_root: &Path,
    dir: &Path,
    tracked: &HashSet<String>,
    found: &mut Vec<EnvFile>,
) -> AppResult<()> {
    let full_dir = if dir.as_os_str().is_empty() {
        repo_root.to_path_buf()
    } else {
        repo_root.join(dir)
    };
    let mut entries = match tokio::fs::read_dir(&full_dir).await {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(runtime_io("read env folder", &err)),
    };
    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(|err| runtime_io("read env folder", &err))?
    {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !is_env_file_name(name) {
            continue;
        }
        let kind = entry
            .file_type()
            .await
            .map_err(|err| runtime_io("stat env file", &err))?;
        if !kind.is_file() {
            continue;
        }
        let relative = if dir.as_os_str().is_empty() {
            PathBuf::from(name)
        } else {
            dir.join(name)
        };
        let key = relative_key(&relative)?;
        found.push(EnvFile {
            example: is_example_env_file(name),
            tracked: tracked.contains(&key),
            relative,
        });
    }
    Ok(())
}

async fn tracked_paths(repo_root: &Path) -> HashSet<String> {
    GitRepoFiles::new()
        .tracked(repo_root)
        .await
        .map_or_default(|files| files.into_iter().map(|(path, _)| path).collect())
}

async fn existing_under(repo_root: &Path, relative: &Path) -> AppResult<PathBuf> {
    let key = relative_key(relative)?;
    let joined = resolve_under(repo_root, &key)?;
    let root = tokio::fs::canonicalize(repo_root)
        .await
        .map_err(|err| runtime_io("resolve repo root", &err))?;
    match tokio::fs::canonicalize(&joined).await {
        Ok(canon) if canon.starts_with(&root) => Ok(joined),
        Ok(_) => Err(AppError::Validation(
            "env file path is outside the repository".into(),
        )),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(AppError::NotFound {
            entity: "env file",
            id: key,
        }),
        Err(err) => Err(runtime_io("resolve env file", &err)),
    }
}

fn relative_key(relative: &Path) -> AppResult<String> {
    relative
        .to_str()
        .map(|text| text.replace('\\', "/"))
        .filter(|text| !text.is_empty())
        .ok_or_else(|| AppError::Validation("env file path is empty or not UTF-8".into()))
}

fn runtime_io(context: &str, err: &std::io::Error) -> AppError {
    AppError::Runtime(format!("{context}: {err}"))
}
