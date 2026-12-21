//! Writes a folder-source `SKILL.md` used by skill integration tests.

#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use std::fs;
use std::path::{Path, PathBuf};

/// Creates `root/src/<name>/SKILL.md` with frontmatter and a `# name` heading.
#[must_use]
pub fn write_skill_folder(root: &Path, name: &str, description: &str) -> PathBuf {
    let dir = root.join("src").join(name);
    fs::create_dir_all(&dir).expect("mkdir");
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {description}\n---\n\n# {name}\n"),
    )
    .expect("md");
    dir
}
