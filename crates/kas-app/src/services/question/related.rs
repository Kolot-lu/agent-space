//! Memory hits attached to a filed coordinator question. Search never auto-answers.

use super::QuestionService;
use crate::AppResult;
use kas_domain::{ChunkSource, MemoryQuery, MemoryRecordId, ProjectId, SearchKind};
use std::fmt::Write;

const RELATED_LIMIT: usize = 3;

impl QuestionService {
    pub(super) async fn related_hits(
        &self,
        project: ProjectId,
        text: &str,
    ) -> AppResult<Vec<(MemoryRecordId, String)>> {
        let results = self
            .memory
            .search(
                project,
                MemoryQuery {
                    text: text.to_owned(),
                    kinds: vec![
                        SearchKind::Decision,
                        SearchKind::Fact,
                        SearchKind::Rule,
                        SearchKind::Contract,
                        SearchKind::KnownIssue,
                    ],
                    path: None,
                    repo: None,
                    limit: RELATED_LIMIT,
                },
            )
            .await?;
        Ok(results
            .hits
            .into_iter()
            .filter_map(|hit| match hit.source {
                ChunkSource::Record(id) => Some((id, hit.title)),
                _ => None,
            })
            .collect())
    }
}

pub(super) fn append_related(body: &mut String, related: &[(MemoryRecordId, String)]) {
    if related.is_empty() {
        return;
    }
    body.push_str("\n\nrelated memory:");
    for (id, title) in related {
        let _ = write!(body, "\n- {id} {title}");
    }
}
