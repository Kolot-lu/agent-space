//! `.env*` files: key names only, never values.

use super::walk::{Scan, read_hit};
use crate::error::IndexError;
use kas_domain::{
    EnvFileFound, env_label_for_file, is_env_file_name, is_example_env_file, parse_dotenv,
};

/// Finds `.env` and `.env.*` files and records key names.
pub(crate) fn detect_env(scan: &Scan) -> Result<Vec<EnvFileFound>, IndexError> {
    let mut found = Vec::new();
    for file in &scan.files {
        if !is_env_file_name(&file.name) {
            continue;
        }
        let Some(text) = read_hit(file)? else {
            continue;
        };
        let parsed = parse_dotenv(&text);
        found.push(EnvFileFound {
            path: file.rel.clone(),
            env: env_label_for_file(&file.name),
            example: is_example_env_file(&file.name),
            keys: {
                let mut keys: Vec<String> =
                    parsed.entries.iter().map(|(key, _)| key.clone()).collect();
                keys.sort();
                keys
            },
            skipped_lines: parsed.skipped_lines,
            offered: false,
            skip_reason: None,
        });
    }
    found.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(found)
}
