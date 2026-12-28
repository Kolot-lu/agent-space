//! `manifest.json` wire form and conversion to the port types.

use kas_app::{
    ARCHIVE_FORMAT, ARCHIVE_FORMAT_VERSION, AppError, AppResult, ArchiveManifest, ArchiveOptions,
    ArchiveOrigin, EntityEntry, ManifestProject,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
struct EntityDto {
    rows: u64,
    sha256: String,
}

#[derive(Serialize, Deserialize)]
struct ProjectDto {
    id: String,
    name: String,
    dir: String,
    entities: BTreeMap<String, EntityDto>,
}

#[derive(Serialize, Deserialize)]
struct SourceDto {
    device_name: String,
    os: String,
}

#[derive(Serialize, Deserialize)]
struct OptionsDto {
    include_history: bool,
    include_index: bool,
    include_attachments: bool,
}

#[derive(Serialize, Deserialize)]
struct ManifestDto {
    format: String,
    format_version: u32,
    app_version: String,
    exported_at: String,
    source: SourceDto,
    kind: String,
    projects: Vec<ProjectDto>,
    options: OptionsDto,
}

/// Serializes a manifest as pretty JSON bytes.
pub(super) fn to_bytes(manifest: &ArchiveManifest) -> AppResult<Vec<u8>> {
    let dto = ManifestDto {
        format: manifest.format.clone(),
        format_version: manifest.format_version,
        app_version: manifest.app_version.clone(),
        exported_at: manifest.exported_at.clone(),
        source: SourceDto {
            device_name: manifest.source.device_name.clone(),
            os: manifest.source.os.clone(),
        },
        kind: manifest.kind.clone(),
        projects: manifest
            .projects
            .iter()
            .map(|project| ProjectDto {
                id: project.id.clone(),
                name: project.name.clone(),
                dir: project.dir.clone(),
                entities: project
                    .entities
                    .iter()
                    .map(|(file, entry)| {
                        (
                            file.clone(),
                            EntityDto {
                                rows: entry.rows,
                                sha256: entry.sha256.clone(),
                            },
                        )
                    })
                    .collect(),
            })
            .collect(),
        options: OptionsDto {
            include_history: manifest.options.include_history,
            include_index: manifest.options.include_index,
            include_attachments: manifest.options.include_attachments,
        },
    };
    serde_json::to_vec_pretty(&dto).map_err(|err| AppError::Storage(err.to_string()))
}

/// Parses and validates manifest bytes.
pub(super) fn from_bytes(bytes: &[u8]) -> AppResult<ArchiveManifest> {
    let dto: ManifestDto = serde_json::from_slice(bytes)
        .map_err(|err| AppError::Validation(format!("manifest.json is not valid: {err}")))?;
    if dto.format != ARCHIVE_FORMAT {
        return Err(AppError::Validation(
            "not a Kolot Agent Space archive".to_owned(),
        ));
    }
    if dto.format_version > ARCHIVE_FORMAT_VERSION {
        return Err(AppError::Validation(format!(
            "archive format {} is newer than this app supports ({ARCHIVE_FORMAT_VERSION})",
            dto.format_version
        )));
    }
    Ok(ArchiveManifest {
        format: dto.format,
        format_version: dto.format_version,
        app_version: dto.app_version,
        exported_at: dto.exported_at,
        source: ArchiveOrigin {
            device_name: dto.source.device_name,
            os: dto.source.os,
        },
        kind: dto.kind,
        projects: dto
            .projects
            .into_iter()
            .map(|project| ManifestProject {
                id: project.id,
                name: project.name,
                dir: project.dir,
                entities: project
                    .entities
                    .into_iter()
                    .map(|(file, entry)| {
                        (
                            file,
                            EntityEntry {
                                rows: entry.rows,
                                sha256: entry.sha256,
                            },
                        )
                    })
                    .collect(),
            })
            .collect(),
        options: ArchiveOptions {
            include_history: dto.options.include_history,
            include_index: dto.options.include_index,
            include_attachments: dto.options.include_attachments,
        },
    })
}
