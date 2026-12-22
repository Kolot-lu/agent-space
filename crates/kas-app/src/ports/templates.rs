//! Ports for project templates: storage of imported templates and secret placeholders.

use crate::AppResult;
use kas_domain::Redactor;
use serde_json::Value;
use std::collections::BTreeMap;

/// Where an imported template came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredSource {
    /// A `.kastemplate` file on this machine.
    File {
        /// Path the file was read from.
        path: String,
    },
    /// A git repository holding `template.kastemplate`.
    Git {
        /// Repository URL.
        url: String,
        /// Sub-folder of the repo, when the file is not at the root.
        path: Option<String>,
    },
}

/// One imported template row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTemplate {
    /// Row id (a UUID string).
    pub id: String,
    /// Template name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Where it was imported from.
    pub source: StoredSource,
    /// Unix seconds of the import.
    pub imported_at: i64,
    /// The template document as JSON text.
    pub body: String,
}

/// Persistence for imported templates. Starter templates are never stored.
#[async_trait::async_trait]
pub trait TemplateRepo: Send + Sync {
    /// Every imported template, newest first.
    ///
    /// # Errors
    /// Storage failures.
    async fn list(&self) -> AppResult<Vec<StoredTemplate>>;

    /// One imported template; unknown ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Storage failures.
    async fn get(&self, id: &str) -> AppResult<Option<StoredTemplate>>;

    /// Inserts or replaces a row by id.
    ///
    /// # Errors
    /// Storage failures.
    async fn save(&self, template: &StoredTemplate) -> AppResult<()>;

    /// Deletes a row. Unknown ids succeed.
    ///
    /// # Errors
    /// Storage failures.
    async fn delete(&self, id: &str) -> AppResult<()>;
}

/// Replaces secret-looking values with `{"$secret": NAME}` placeholders.
///
/// The archive writer and the template export share this one implementation.
pub trait PlaceholderScrubber: Send + Sync {
    /// Rewrites `value` in place. `file` names the archive entity the value belongs to
    /// (`mcp_servers.jsonl` rewrites env and header bindings; any other name only masks
    /// known secret values inside strings). `names_by_id` maps secret ids to names.
    fn scrub(
        &self,
        file: &str,
        redactor: Option<&Redactor>,
        names_by_id: &BTreeMap<String, String>,
        value: &mut Value,
    );
}
