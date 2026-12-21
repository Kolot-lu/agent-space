//! Shared project-feed append used by report and autonomy services.

use crate::ports::FeedRepo;
use crate::{AppEvent, AppResult, Deps};
use kas_domain::{AgentId, FeedEntry, FeedEntryId, FeedKind, ProjectId};

/// Builds a feed entry, stores it, and optionally publishes [`AppEvent::FeedAppended`].
pub(crate) async fn append_feed_line(
    deps: &Deps,
    feed: &dyn FeedRepo,
    project: ProjectId,
    kind: FeedKind,
    author: Option<AgentId>,
    text: &str,
    publish: bool,
) -> AppResult<FeedEntry> {
    let entry = FeedEntry::new(
        FeedEntryId::from_uuid(deps.ids.next_uuid()),
        project,
        deps.clock.now(),
        kind,
        author,
        text,
    )?;
    let entry = mask_feed_entry(deps, entry).await;
    feed.append(&entry).await?;
    if publish {
        deps.bus.publish(AppEvent::FeedAppended {
            entry: entry.clone(),
        });
    }
    Ok(entry)
}

async fn mask_feed_entry(deps: &Deps, entry: FeedEntry) -> FeedEntry {
    let Some(redaction) = deps.redaction.get() else {
        return entry;
    };
    match redaction.ensure(entry.project()).await {
        Ok(redactor) => {
            entry.map_text(|text| crate::services::secrets::mask_owned(&redactor, text))
        }
        Err(_) => entry,
    }
}
