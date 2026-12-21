//! In-memory [`SkillFiles`] fake. Folder sources are read from disk once, then kept in maps.

use crate::ports::{ImportedSkill, SkillFiles, SkillText};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{SkillName, SkillSource};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

type Tree = Vec<(String, Vec<u8>)>;

/// Skill trees keyed by library directory.
#[derive(Default)]
pub struct FakeSkillFiles {
    trees: Mutex<HashMap<PathBuf, Tree>>,
    fail_materialize: AtomicBool,
}

impl FakeSkillFiles {
    /// Empty skill store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes later [`SkillFiles::materialize`] calls fail.
    pub fn fail_materialize(&self) {
        self.fail_materialize.store(true, Ordering::SeqCst);
    }
}

#[async_trait::async_trait]
impl SkillFiles for FakeSkillFiles {
    async fn import(
        &self,
        source: &SkillSource,
        dest_root: &Path,
        expected: &SkillName,
    ) -> AppResult<ImportedSkill> {
        let src = folder_of(source)?;
        let tree = load_tree(Path::new(src))?;
        let md = skill_md(&tree)?;
        let (name, description, _) = split_front(md)?;
        if name != *expected {
            return Err(AppError::Validation(
                "SKILL.md name does not match the skill name".into(),
            ));
        }
        let dir = dest_root.join(expected.as_str());
        let digest = hash_tree(&tree);
        lock(&self.trees).insert(dir.clone(), tree);
        Ok(ImportedSkill {
            name,
            description,
            digest,
            dir,
        })
    }

    async fn read(&self, dir: &Path) -> AppResult<SkillText> {
        let trees = lock(&self.trees);
        let tree = trees
            .get(dir)
            .ok_or_else(|| AppError::Validation("skill folder has no SKILL.md".into()))?;
        let (_, _, body) = split_front(skill_md(tree)?)?;
        Ok(SkillText {
            body,
            files: tree.iter().map(|(rel, _)| rel.clone()).collect(),
        })
    }

    async fn materialize(
        &self,
        from: &Path,
        tree: &Path,
        slot: &str,
        kept: &[SkillName],
    ) -> AppResult<()> {
        if self.fail_materialize.load(Ordering::SeqCst) {
            return Err(AppError::Runtime("skill materialize failed".into()));
        }
        let name = from
            .file_name()
            .and_then(|part| part.to_str())
            .ok_or_else(|| AppError::Validation("skill dir has no name".into()))?;
        SkillName::new(name).map_err(AppError::from)?;
        let dest = tree.join(slot).join(name);
        let files = lock(&self.trees).get(from).cloned().unwrap_or_default();
        write_tree(&dest, &files)?;
        lock(&self.trees).insert(dest, files);
        prune_dirs(&tree.join(slot), kept, name);
        Ok(())
    }

    async fn remove(&self, dir: &Path) -> AppResult<()> {
        lock(&self.trees).retain(|path, _| path != dir && !path.starts_with(dir));
        if dir.exists() {
            fs::remove_dir_all(dir).map_err(|err| AppError::Runtime(err.to_string()))?;
        }
        Ok(())
    }
}

fn folder_of(source: &SkillSource) -> AppResult<&str> {
    match source {
        SkillSource::Folder { path } | SkillSource::Repo { path } => Ok(path),
        SkillSource::Git { .. } => Err(AppError::Validation(
            "fake skill files do not clone git sources".into(),
        )),
    }
}

fn load_tree(root: &Path) -> AppResult<Tree> {
    let mut tree = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).map_err(|err| AppError::Runtime(err.to_string()))? {
            let entry = entry.map_err(|err| AppError::Runtime(err.to_string()))?;
            if entry.file_name() == ".git" {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(rel) = path.strip_prefix(root) {
                let bytes = fs::read(&path).map_err(|err| AppError::Runtime(err.to_string()))?;
                tree.push((rel.to_string_lossy().replace('\\', "/"), bytes));
            }
        }
    }
    tree.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(tree)
}

fn skill_md(tree: &Tree) -> AppResult<&str> {
    tree.iter()
        .find(|(rel, _)| rel == "SKILL.md")
        .and_then(|(_, bytes)| std::str::from_utf8(bytes).ok())
        .ok_or_else(|| AppError::Validation("skill folder has no SKILL.md".into()))
}

fn split_front(text: &str) -> AppResult<(SkillName, String, String)> {
    let rest = text
        .strip_prefix("---\n")
        .ok_or_else(|| AppError::Validation("SKILL.md must start with ---".into()))?;
    let (front, body) = rest
        .split_once("\n---")
        .ok_or_else(|| AppError::Validation("SKILL.md front matter is not closed".into()))?;
    let mut name = String::new();
    let mut description = String::new();
    for line in front.lines() {
        if let Some(value) = line.strip_prefix("name:") {
            value.trim().clone_into(&mut name);
        } else if let Some(value) = line.strip_prefix("description:") {
            value.trim().clone_into(&mut description);
        }
    }
    if description.is_empty() {
        return Err(AppError::Validation(
            "SKILL.md front matter needs description".into(),
        ));
    }
    Ok((
        SkillName::new(name).map_err(AppError::from)?,
        description,
        body.strip_prefix('\n').unwrap_or(body).to_owned(),
    ))
}

fn hash_tree(tree: &Tree) -> String {
    let mut hasher = Sha256::new();
    for (rel, bytes) in tree {
        hasher.update(rel.as_bytes());
        hasher.update(bytes);
    }
    hex::encode(hasher.finalize())
}

fn write_tree(dest: &Path, tree: &Tree) -> AppResult<()> {
    if dest.exists() {
        fs::remove_dir_all(dest).map_err(|err| AppError::Runtime(err.to_string()))?;
    }
    for (rel, bytes) in tree {
        let path = dest.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| AppError::Runtime(err.to_string()))?;
        }
        fs::write(path, bytes).map_err(|err| AppError::Runtime(err.to_string()))?;
    }
    Ok(())
}

fn prune_dirs(root: &Path, keep: &[SkillName], current: &str) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(label) = file_name.to_str() else {
            continue;
        };
        let kept = label == current || keep.iter().any(|item| item.as_str() == label);
        if !kept && entry.path().is_dir() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
