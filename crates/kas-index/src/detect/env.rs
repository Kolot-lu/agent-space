//! `.env*` files: key names only, never values.

use super::walk::{Scan, read_hit};
use crate::error::IndexError;
use kas_domain::{EnvFileFound, is_env_file_name};

/// Finds `.env` and `.env.*` files and records key names; empty values are listed apart.
pub(crate) fn detect_env(scan: &Scan) -> Result<Vec<EnvFileFound>, IndexError> {
    let mut found = Vec::new();
    for file in &scan.files {
        if !is_env_file_name(&file.name) {
            continue;
        }
        let Some(text) = read_hit(file)? else {
            continue;
        };
        found.push(EnvFileFound::from_dotenv(
            file.rel.clone(),
            &file.name,
            &text,
        ));
    }
    found.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(found)
}
