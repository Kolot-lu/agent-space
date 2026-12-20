//! In-memory [`EnvFiles`] for service tests.

use crate::ports::{EnvFile, EnvFiles, ParsedEnv};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{SecretValue, is_example_env_file, parse_dotenv};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

struct StoredFile {
    file: EnvFile,
    text: String,
}

/// Scriptable `.env*` files keyed by repository root and relative path.
#[derive(Default)]
pub struct FakeEnvFiles {
    files: Mutex<HashMap<(PathBuf, PathBuf), StoredFile>>,
}

impl FakeEnvFiles {
    /// Empty file set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Plants a file. `example` is derived from the relative name.
    pub fn put(&self, repo_root: &Path, relative: impl Into<PathBuf>, text: &str, tracked: bool) {
        let relative = relative.into();
        let example = relative
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_example_env_file);
        lock(&self.files).insert(
            (repo_root.to_path_buf(), relative.clone()),
            StoredFile {
                file: EnvFile {
                    relative,
                    tracked,
                    example,
                },
                text: text.to_owned(),
            },
        );
    }

    /// Whether a planted file is still present.
    #[must_use]
    pub fn contains(&self, repo_root: &Path, relative: &Path) -> bool {
        lock(&self.files).contains_key(&(repo_root.to_path_buf(), relative.to_path_buf()))
    }
}

fn lookup<'a>(
    files: &'a HashMap<(PathBuf, PathBuf), StoredFile>,
    repo_root: &Path,
    relative: &Path,
) -> Option<&'a StoredFile> {
    files.get(&(repo_root.to_path_buf(), relative.to_path_buf()))
}

#[async_trait::async_trait]
impl EnvFiles for FakeEnvFiles {
    async fn find(&self, repo_root: &Path) -> AppResult<Vec<EnvFile>> {
        let mut items: Vec<EnvFile> = lock(&self.files)
            .iter()
            .filter(|((root, _), _)| root == repo_root)
            .map(|(_, stored)| stored.file.clone())
            .collect();
        items.sort_by(|left, right| left.relative.cmp(&right.relative));
        Ok(items)
    }

    async fn read(&self, repo_root: &Path, relative: &Path) -> AppResult<ParsedEnv> {
        let files = lock(&self.files);
        let stored = lookup(&files, repo_root, relative).ok_or_else(|| AppError::NotFound {
            entity: "env file",
            id: relative.display().to_string(),
        })?;
        Ok(parse_pairs(&stored.text))
    }

    async fn delete(&self, repo_root: &Path, relative: &Path) -> AppResult<()> {
        if relative
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return Err(AppError::Validation(
                "env file path is outside the repository".into(),
            ));
        }
        let mut files = lock(&self.files);
        let key = (repo_root.to_path_buf(), relative.to_path_buf());
        let Some(stored) = files.get(&key) else {
            return Err(AppError::NotFound {
                entity: "env file",
                id: relative.display().to_string(),
            });
        };
        if stored.file.tracked {
            return Err(AppError::Validation(
                "tracked env files cannot be deleted".into(),
            ));
        }
        files.remove(&key);
        Ok(())
    }
}

fn parse_pairs(text: &str) -> ParsedEnv {
    let parsed = parse_dotenv(text);
    let mut skipped_lines = parsed.skipped_lines;
    let mut pairs = Vec::new();
    for (key, value) in parsed.entries {
        match SecretValue::new(value) {
            Ok(secret) => pairs.push((key, secret)),
            Err(_) => skipped_lines += 1,
        }
    }
    ParsedEnv {
        pairs,
        skipped_lines,
    }
}
