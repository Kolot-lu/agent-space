//! Context pack domain types ↔ wire DTOs.

use super::time::unix_millis;
use kas_app::ports::ContextSnapshot;
use kas_domain::{
    ContextPack, PackItem, PackSection, PackSectionKind as DomainSection, PackSource,
};
use kas_protocol::{
    AgentId, MemoryRecordId, MessageId, PackItemView, PackSectionKind, PackSectionView,
    PackSourceView, TaskContextKind, TaskContextView, TaskId,
};

/// Maps a delivered snapshot onto the wire view.
#[must_use]
pub(crate) fn snapshot_view(snapshot: &ContextSnapshot) -> TaskContextView {
    let mut view = pack_view(&snapshot.pack, TaskContextKind::AtStart);
    view.agent_id = Some(AgentId::new(snapshot.agent.to_string()));
    view.delivered_at = Some(unix_millis(snapshot.delivered_at));
    view
}

/// Maps a freshly built pack onto the live wire view.
#[must_use]
pub(crate) fn live_view(pack: &ContextPack) -> TaskContextView {
    pack_view(pack, TaskContextKind::Live)
}

fn pack_view(pack: &ContextPack, kind: TaskContextKind) -> TaskContextView {
    TaskContextView {
        kind,
        agent_id: None,
        delivered_at: None,
        budget: pack.budget,
        tokens: pack.tokens,
        sections: pack.sections.iter().map(section_view).collect(),
        notes: pack.notes.clone(),
    }
}

fn section_view(section: &PackSection) -> PackSectionView {
    PackSectionView {
        kind: section_kind(section.kind),
        tokens: section.tokens,
        dropped: section.dropped,
        items: section.items.iter().map(item_view).collect(),
    }
}

fn item_view(item: &PackItem) -> PackItemView {
    PackItemView {
        text: item.text.clone(),
        tokens: item.tokens,
        source: source_view(&item.source),
    }
}

fn section_kind(kind: DomainSection) -> PackSectionKind {
    match kind {
        DomainSection::Task => PackSectionKind::Task,
        DomainSection::Overview => PackSectionKind::Overview,
        DomainSection::Modules => PackSectionKind::Modules,
        DomainSection::CodeMap => PackSectionKind::CodeMap,
        DomainSection::Records => PackSectionKind::Records,
        DomainSection::Rules => PackSectionKind::Rules,
        DomainSection::Messages => PackSectionKind::Messages,
        DomainSection::Skills => PackSectionKind::Skills,
    }
}

fn source_view(source: &PackSource) -> PackSourceView {
    match source {
        PackSource::Task(id) => PackSourceView::Task {
            id: TaskId::new(id.to_string()),
        },
        PackSource::Record(id) => PackSourceView::Record {
            id: MemoryRecordId::new(id.to_string()),
        },
        PackSource::Summary { path } => PackSourceView::Summary { path: path.clone() },
        PackSource::Symbol { path, qualified } => PackSourceView::Symbol {
            path: path.clone(),
            qualified: qualified.clone(),
        },
        PackSource::Message(id) => PackSourceView::Message {
            id: MessageId::new(id.to_string()),
        },
    }
}
