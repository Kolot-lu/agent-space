//! Memory search hits and authored record views.

use super::message::sender;
use super::time::unix_millis;
use kas_app::services::{MemoryHitView, MemorySearchPage};
use kas_domain::{
    MemoryKind as DomainKind, MemoryRecord, RecordLink, RecordStatus as DomainStatus,
    SearchKind as DomainSearchKind, SearchMode as DomainMode,
};
use kas_protocol::{
    KindCount, MemoryHit, MemoryKind, MemoryRecordId, MemoryRecordView, MemorySearchView,
    RecordStatus, RecordVersion, SearchKind, SearchMode,
};

/// Maps a UI search page onto the wire DTO.
#[must_use]
pub(crate) fn memory_search(page: &MemorySearchPage) -> MemorySearchView {
    MemorySearchView {
        mode: search_mode(page.mode),
        hits: page.hits.iter().map(memory_hit).collect(),
        counts: page
            .counts
            .iter()
            .map(|(kind, count)| KindCount {
                kind: search_kind(*kind),
                count: *count,
            })
            .collect(),
    }
}

/// Maps a record and its history onto the inspector DTO. `history[0]` is `record`.
#[must_use]
pub(crate) fn memory_record_view(
    record: &MemoryRecord,
    history: &[MemoryRecord],
) -> MemoryRecordView {
    MemoryRecordView {
        id: MemoryRecordId::new(record.id().to_string()),
        kind: memory_kind(record.kind()),
        title: record.title().to_owned(),
        body: record.body().to_owned(),
        tags: record.tags().to_vec(),
        status: record_status(record.status()),
        author: sender(record.author()),
        created_at: unix_millis(record.created_at()),
        path: first_path(record),
        history: history.iter().map(record_version).collect(),
    }
}

/// Wire memory kind → domain.
#[must_use]
pub(crate) fn memory_kind_in(kind: MemoryKind) -> DomainKind {
    match kind {
        MemoryKind::Decision => DomainKind::Decision,
        MemoryKind::Contract => DomainKind::Contract,
        MemoryKind::Fact => DomainKind::Fact,
        MemoryKind::KnownIssue => DomainKind::KnownIssue,
        MemoryKind::Learning => DomainKind::Learning,
        MemoryKind::Rule => DomainKind::Rule,
    }
}

/// Wire search kind → domain.
#[must_use]
pub(crate) fn search_kind_in(kind: SearchKind) -> DomainSearchKind {
    match kind {
        SearchKind::Decision => DomainSearchKind::Decision,
        SearchKind::Contract => DomainSearchKind::Contract,
        SearchKind::Fact => DomainSearchKind::Fact,
        SearchKind::KnownIssue => DomainSearchKind::KnownIssue,
        SearchKind::Learning => DomainSearchKind::Learning,
        SearchKind::Rule => DomainSearchKind::Rule,
        SearchKind::Symbol => DomainSearchKind::Symbol,
        SearchKind::Summary => DomainSearchKind::Summary,
        SearchKind::Plan => DomainSearchKind::Plan,
    }
}

fn memory_hit(hit: &MemoryHitView) -> MemoryHit {
    MemoryHit {
        kind: search_kind(hit.kind),
        record_id: hit.record_id.map(|id| MemoryRecordId::new(id.to_string())),
        title: hit.title.clone(),
        snippet: hit.snippet.clone(),
        path: hit.path.clone(),
        score: hit.score,
        supersedes_title: hit.supersedes_title.clone(),
    }
}

fn record_version(record: &MemoryRecord) -> RecordVersion {
    RecordVersion {
        id: MemoryRecordId::new(record.id().to_string()),
        body: record.body().to_owned(),
        author: sender(record.author()),
        created_at: unix_millis(record.created_at()),
        status: record_status(record.status()),
    }
}

fn first_path(record: &MemoryRecord) -> Option<String> {
    record.links().iter().find_map(|link| match link {
        RecordLink::Path(path) => Some(path.clone()),
        RecordLink::Task(_) | RecordLink::Record(_) => None,
    })
}

fn memory_kind(kind: DomainKind) -> MemoryKind {
    match kind {
        DomainKind::Decision => MemoryKind::Decision,
        DomainKind::Contract => MemoryKind::Contract,
        DomainKind::Fact => MemoryKind::Fact,
        DomainKind::KnownIssue => MemoryKind::KnownIssue,
        DomainKind::Learning => MemoryKind::Learning,
        DomainKind::Rule => MemoryKind::Rule,
    }
}

fn record_status(status: DomainStatus) -> RecordStatus {
    match status {
        DomainStatus::Active => RecordStatus::Active,
        DomainStatus::Proposed => RecordStatus::Proposed,
        DomainStatus::Superseded => RecordStatus::Superseded,
        DomainStatus::Retired => RecordStatus::Retired,
    }
}

fn search_kind(kind: DomainSearchKind) -> SearchKind {
    match kind {
        DomainSearchKind::Decision => SearchKind::Decision,
        DomainSearchKind::Contract => SearchKind::Contract,
        DomainSearchKind::Fact => SearchKind::Fact,
        DomainSearchKind::KnownIssue => SearchKind::KnownIssue,
        DomainSearchKind::Learning => SearchKind::Learning,
        DomainSearchKind::Rule => SearchKind::Rule,
        DomainSearchKind::Symbol => SearchKind::Symbol,
        DomainSearchKind::Summary => SearchKind::Summary,
        DomainSearchKind::Plan => SearchKind::Plan,
    }
}

fn search_mode(mode: DomainMode) -> SearchMode {
    match mode {
        DomainMode::Hybrid => SearchMode::Hybrid,
        DomainMode::KeywordOnly => SearchMode::KeywordOnly,
    }
}
