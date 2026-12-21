//! Doctor lines for project secret redaction.

use kas_app::{ProjectRepo, SecretRedaction, SecretStore};
use std::path::Path;
use std::sync::Arc;

const HONEST_LIMIT: &str = "an agent with a shell can still read a value it got injected and send it somewhere. Redaction keeps values out of transcripts, stored data and the model's context in normal use; it is not a sandbox. Use test-only credentials for agents.";

/// Doctor lines for the default data directory.
pub(crate) async fn redaction_lines() -> Vec<String> {
    match crate::config::default_data_dir() {
        Ok(data_dir) => redaction_lines_for(&data_dir).await,
        Err(_) => format_lines(0),
    }
}

/// Same as [`redaction_lines`] for a given data directory (tests pass a temp dir).
pub(crate) async fn redaction_lines_for(data_dir: &Path) -> Vec<String> {
    format_lines(count_values(data_dir).await)
}

/// Formats the redaction status and the honest-limit sentence.
#[must_use]
pub(crate) fn format_lines(values: usize) -> Vec<String> {
    vec![
        format!("secrets redaction: on ({values} values)"),
        HONEST_LIMIT.to_owned(),
    ]
}

async fn count_values(data_dir: &Path) -> usize {
    let path = data_dir.join("kas.db");
    let Ok(store) = (if path.is_file() {
        kas_store::open(&path)
    } else {
        kas_store::open_in_memory()
    }) else {
        return 0;
    };
    let Ok(projects) = store.projects().list().await else {
        return 0;
    };
    let ids: Vec<_> = projects.iter().map(kas_domain::Project::id).collect();
    let redaction = SecretRedaction::new(
        Arc::new(store.secrets()),
        Arc::new(crate::compose::vault_chain(data_dir)) as Arc<dyn SecretStore>,
        Arc::new(store.agents()),
    );
    redaction.value_count(&ids).await.unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::format_lines;

    #[test]
    fn doctor_line_includes_count_and_honest_limit() {
        let lines = format_lines(2);
        assert_eq!(lines[0], "secrets redaction: on (2 values)");
        assert!(lines[1].contains("not a sandbox"));
        assert!(lines[1].contains("test-only credentials"));
    }
}
