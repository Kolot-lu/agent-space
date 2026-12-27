//! Doctor lines for project secret redaction.

use crate::secrets_backend::SecretsBackend;
use kas_app::{ProjectRepo, SecretRedaction};
use std::path::Path;
use std::sync::Arc;

const HONEST_LIMIT: &str = "an agent with a shell can still read a value it got injected and send it somewhere. Redaction keeps values out of transcripts, stored data and the model's context in normal use; it is not a sandbox. Use test-only credentials for agents.";

/// Doctor lines for the default data directory: the backend in use, then redaction.
pub(crate) async fn redaction_lines(backend: SecretsBackend) -> Vec<String> {
    let values = match crate::config::default_data_dir() {
        Ok(data_dir) => count_values(&data_dir, backend).await,
        Err(_) => 0,
    };
    let mut lines = vec![format!("secrets backend: {}", backend.label())];
    lines.extend(format_lines(values));
    lines
}

/// Formats the redaction status and the honest-limit sentence.
#[must_use]
pub(crate) fn format_lines(values: usize) -> Vec<String> {
    vec![
        format!("secrets redaction: on ({values} values)"),
        HONEST_LIMIT.to_owned(),
    ]
}

async fn count_values(data_dir: &Path, backend: SecretsBackend) -> usize {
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
    // Nothing to count, so do not create a file vault just to say so.
    if ids.is_empty() {
        return 0;
    }
    let Ok(vault) = backend.open(data_dir) else {
        return 0;
    };
    let redaction =
        SecretRedaction::new(Arc::new(store.secrets()), vault, Arc::new(store.agents()));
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
