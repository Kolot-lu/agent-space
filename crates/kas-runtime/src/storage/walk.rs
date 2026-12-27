//! Zone walk: worktrees, caches, tmp, artifacts and leftover paths.

use super::size::{device_id, modified_at, tree_bytes};
use super::volume::volume_space;
use crate::RuntimeError;
use kas_app::{ScanSnapshot, ScannedNode};
use kas_domain::{StorageItemKind, is_cache_dir_name};
use std::path::{Path, PathBuf};

pub(super) fn scan_zone_fs(
    zone: &Path,
    legacy: Option<&Path>,
) -> Result<ScanSnapshot, RuntimeError> {
    let mut items = Vec::new();
    if zone.exists() {
        let device = zone_device(zone)?;
        items.extend(walk_zone(zone, device)?);
    }
    if let Some(legacy) = legacy
        && legacy.exists()
    {
        let device = zone_device(legacy)?;
        items.extend(walk_worktrees(legacy, legacy, device, true)?);
    }
    let (volume_free_bytes, volume_total_bytes) = volume_space(&volume_sample_path(zone));
    Ok(ScanSnapshot {
        items,
        volume_free_bytes,
        volume_total_bytes,
    })
}

/// Path used to sample the zone volume. A missing zone still sits on the parent's disk.
fn volume_sample_path(zone: &Path) -> PathBuf {
    if zone.exists() {
        return zone.to_path_buf();
    }
    zone.parent()
        .filter(|parent| parent.exists())
        .map_or_else(|| zone.to_path_buf(), Path::to_path_buf)
}

fn zone_device(path: &Path) -> Result<u64, RuntimeError> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|source| RuntimeError::io(format!("stat {}", path.display()), source))?;
    Ok(device_id(&meta))
}

fn walk_zone(zone: &Path, device: u64) -> Result<Vec<ScannedNode>, RuntimeError> {
    let mut items = Vec::new();
    let entries = std::fs::read_dir(zone)
        .map_err(|source| RuntimeError::io(format!("read {}", zone.display()), source))?;
    for entry in entries {
        let entry =
            entry.map_err(|source| RuntimeError::io(format!("read {}", zone.display()), source))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let path = entry.path();
        match name.as_ref() {
            // `idle` holds the working folders of agents without a checkout; cleanup must not
            // take one away.
            ".gitignore" | "README.txt" | "idle" => {}
            "worktrees" => {
                items.extend(walk_worktrees(zone, &path, device, false)?);
            }
            "tmp" => items.extend(walk_named_children(
                zone,
                &path,
                device,
                StorageItemKind::Temp,
            )?),
            "artifacts" => {
                items.extend(walk_named_children(
                    zone,
                    &path,
                    device,
                    StorageItemKind::Artifact,
                )?);
            }
            _ => items.push(other_node(zone, &path, device)?),
        }
    }
    Ok(items)
}

fn walk_worktrees(
    rel_root: &Path,
    dir: &Path,
    device: u64,
    legacy: bool,
) -> Result<Vec<ScannedNode>, RuntimeError> {
    let mut items = Vec::new();
    if !dir.is_dir() {
        return Ok(items);
    }
    for agent_path in list_dirs(dir)? {
        for repo_path in list_dirs(&agent_path)? {
            items.push(worktree_node(rel_root, &repo_path, device, legacy)?);
        }
    }
    Ok(items)
}

fn worktree_node(
    rel_root: &Path,
    path: &Path,
    device: u64,
    legacy: bool,
) -> Result<ScannedNode, RuntimeError> {
    let (bytes, modified_at) = tree_bytes(path, device)?;
    let rel = if legacy {
        format!("legacy/{}", rel_from(rel_root, path))
    } else {
        rel_from(rel_root, path)
    };
    Ok(ScannedNode {
        kind: StorageItemKind::Worktree,
        rel_path: rel.clone(),
        abs_path: path.to_path_buf(),
        bytes,
        modified_at,
        children: cache_children(path, device, &rel)?,
        dirty: false,
        unmerged: false,
    })
}

fn cache_children(
    worktree: &Path,
    device: u64,
    parent_rel: &str,
) -> Result<Vec<ScannedNode>, RuntimeError> {
    let mut children = Vec::new();
    collect_caches(worktree, worktree, device, parent_rel, &mut children)?;
    Ok(children)
}

fn collect_caches(
    worktree: &Path,
    dir: &Path,
    device: u64,
    parent_rel: &str,
    out: &mut Vec<ScannedNode>,
) -> Result<(), RuntimeError> {
    let meta = std::fs::symlink_metadata(dir)
        .map_err(|source| RuntimeError::io(format!("stat {}", dir.display()), source))?;
    if meta.file_type().is_symlink() || !meta.is_dir() || device_id(&meta) != device {
        return Ok(());
    }
    for path in list_paths(dir)? {
        let name = path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        let child_meta = std::fs::symlink_metadata(&path)
            .map_err(|source| RuntimeError::io(format!("stat {}", path.display()), source))?;
        if child_meta.file_type().is_symlink() {
            continue;
        }
        if child_meta.is_dir() && is_cache_dir_name(&name) {
            out.push(cache_node(worktree, path, device, parent_rel)?);
            continue;
        }
        if child_meta.is_dir() {
            collect_caches(worktree, &path, device, parent_rel, out)?;
        }
    }
    Ok(())
}

fn walk_named_children(
    zone: &Path,
    dir: &Path,
    device: u64,
    kind: StorageItemKind,
) -> Result<Vec<ScannedNode>, RuntimeError> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for path in list_paths(dir)? {
        items.push(leaf_node(zone, path, device, kind)?);
    }
    Ok(items)
}

fn other_node(zone: &Path, path: &Path, device: u64) -> Result<ScannedNode, RuntimeError> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|source| RuntimeError::io(format!("stat {}", path.display()), source))?;
    let (bytes, modified) = if meta.file_type().is_symlink() {
        (0, modified_at(&meta))
    } else {
        tree_bytes(path, device)?
    };
    Ok(ScannedNode {
        kind: StorageItemKind::Other,
        rel_path: rel_from(zone, path),
        abs_path: path.to_path_buf(),
        bytes,
        modified_at: modified,
        children: Vec::new(),
        dirty: false,
        unmerged: false,
    })
}

fn list_paths(dir: &Path) -> Result<Vec<PathBuf>, RuntimeError> {
    let entries = std::fs::read_dir(dir)
        .map_err(|source| RuntimeError::io(format!("read {}", dir.display()), source))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|source| RuntimeError::io(format!("read {}", dir.display()), source))?;
        paths.push(entry.path());
    }
    Ok(paths)
}

fn list_dirs(dir: &Path) -> Result<Vec<PathBuf>, RuntimeError> {
    Ok(list_paths(dir)?
        .into_iter()
        .filter(|path| path.is_dir())
        .collect())
}

fn cache_node(
    worktree: &Path,
    path: PathBuf,
    device: u64,
    parent_rel: &str,
) -> Result<ScannedNode, RuntimeError> {
    let (bytes, modified_at) = tree_bytes(&path, device)?;
    let rel = format!("{parent_rel}/{}", rel_from(worktree, &path));
    Ok(ScannedNode {
        kind: StorageItemKind::Cache,
        rel_path: rel,
        abs_path: path,
        bytes,
        modified_at,
        children: Vec::new(),
        dirty: false,
        unmerged: false,
    })
}

fn leaf_node(
    zone: &Path,
    path: PathBuf,
    device: u64,
    kind: StorageItemKind,
) -> Result<ScannedNode, RuntimeError> {
    let (bytes, modified_at) = tree_bytes(&path, device)?;
    Ok(ScannedNode {
        kind,
        rel_path: rel_from(zone, &path),
        abs_path: path,
        bytes,
        modified_at,
        children: Vec::new(),
        dirty: false,
        unmerged: false,
    })
}

fn rel_from(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map_or_else(|_| path.to_string_lossy(), |rel| rel.to_string_lossy())
        .replace('\\', "/")
}
