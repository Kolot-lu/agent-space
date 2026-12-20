//! Import/export rule DTOs ↔ application types.

use super::rules::{rule_issue, rule_scope_out};
use kas_app::{ImportPreview, ImportSource};
use kas_domain::{ExportFile, RuleFileFormat as DomainFormat};
use kas_protocol::{
    RuleExportFile, RuleFileFormat, RuleImportCandidate, RuleImportPreview, RuleImportSource,
};

/// Domain file format → wire.
#[must_use]
pub(crate) fn rule_format_out(format: DomainFormat) -> RuleFileFormat {
    match format {
        DomainFormat::AgentsMd => RuleFileFormat::AgentsMd,
        DomainFormat::ClaudeMd => RuleFileFormat::ClaudeMd,
        DomainFormat::CursorMdc => RuleFileFormat::CursorMdc,
    }
}

/// Wire file format → domain.
#[must_use]
pub(crate) fn rule_format_in(format: RuleFileFormat) -> DomainFormat {
    match format {
        RuleFileFormat::AgentsMd => DomainFormat::AgentsMd,
        RuleFileFormat::ClaudeMd => DomainFormat::ClaudeMd,
        RuleFileFormat::CursorMdc => DomainFormat::CursorMdc,
    }
}

/// Maps an import source onto the wire DTO.
#[must_use]
pub(crate) fn rule_import_source(source: &ImportSource) -> RuleImportSource {
    RuleImportSource {
        path: source.path.clone(),
        format: rule_format_out(source.format),
        lines: source.lines,
    }
}

/// Maps an import preview onto the wire DTO.
#[must_use]
pub(crate) fn rule_import_preview(preview: &ImportPreview) -> RuleImportPreview {
    RuleImportPreview {
        path: preview.path.clone(),
        format: rule_format_out(preview.format),
        candidates: preview
            .items
            .iter()
            .map(|item| RuleImportCandidate {
                title: item.candidate.title.clone(),
                body: item.candidate.body.clone(),
                scope: rule_scope_out(&item.candidate.scope),
                tags: item.candidate.tags.clone(),
                line: item.candidate.line,
                issues: item.issues.iter().map(rule_issue).collect(),
            })
            .collect(),
    }
}

/// Maps a rendered export file onto the wire DTO.
#[must_use]
pub(crate) fn rule_export_file(file: &ExportFile) -> RuleExportFile {
    RuleExportFile {
        path: file.path.clone(),
        content: file.content.clone(),
    }
}
