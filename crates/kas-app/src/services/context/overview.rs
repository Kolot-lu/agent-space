//! The project overview of a pack, left out when it only tells about one folder.

use super::ContextService;
use super::text::pack_section;
use crate::AppResult;
use kas_domain::{PackSection, PackSectionKind, Task};

impl ContextService {
    pub(super) async fn overview_section(
        &self,
        task: &Task,
        notes: &mut Vec<String>,
    ) -> AppResult<PackSection> {
        let mut items = Vec::new();
        if let Some(item) = self.summary_item(task, "").await? {
            let folders = self.memory.top_folders(task.project_id()).await?;
            match only_folder(&item.text, &folders) {
                Some(folder) => notes.push(format!("overview: left out, it only covers {folder}/")),
                None => items.push(item),
            }
        }
        Ok(pack_section(PackSectionKind::Overview, items))
    }
}

/// The single top-level folder `text` names, when the project has more than one.
fn only_folder<'a>(text: &str, folders: &'a [String]) -> Option<&'a str> {
    if folders.len() < 2 {
        return None;
    }
    let words: Vec<String> = text
        .split(|ch: char| !(ch.is_alphanumeric() || ch == '-' || ch == '_'))
        .map(str::to_lowercase)
        .collect();
    let mut named = folders
        .iter()
        .filter(|folder| words.contains(&folder.to_lowercase()));
    match (named.next(), named.next()) {
        (Some(folder), None) => Some(folder),
        _ => None,
    }
}
