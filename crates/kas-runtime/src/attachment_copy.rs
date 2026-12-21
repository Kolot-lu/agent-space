//! Copy an unpacked attachment tree into a repo folder.

use kas_app::{AppError, AppResult, CopySummary};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const COPY_BUF: usize = 8 * 1024;
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);
const LINK_MSG: &str = "Target path goes through a link";
const EXISTS_MSG: &str = "Target folder already exists";

/// Copies regular files and directories from `source` into `repo_root`/`target`.
pub(crate) fn copy_unpacked_blocking(
    source: &Path,
    repo_root: &Path,
    target: &Path,
    overwrite: bool,
) -> AppResult<CopySummary> {
    refuse_bad_source(source)?;
    let dest = dest_under_repo(repo_root, target)?;
    if dest_exists(&dest) && !overwrite {
        return Err(AppError::Validation(EXISTS_MSG.into()));
    }
    if overwrite {
        return copy_overwrite(source, &dest);
    }
    copy_new_folder(source, &dest)
}

pub(crate) fn dest_exists_under(repo_root: &Path, target: &Path) -> bool {
    dest_under_repo(repo_root, target).map_or(true, |dest| dest_exists(&dest))
}

pub(crate) fn for_each_chunk(
    from: &Path,
    mut on_chunk: impl FnMut(&[u8]) -> AppResult<()>,
) -> AppResult<u64> {
    let mut input =
        File::open(from).map_err(|err| AppError::Runtime(format!("read copy source: {err}")))?;
    let mut buf = [0_u8; COPY_BUF];
    let mut size = 0_u64;
    loop {
        let n = input
            .read(&mut buf)
            .map_err(|err| AppError::Runtime(format!("read copy source: {err}")))?;
        if n == 0 {
            break;
        }
        on_chunk(&buf[..n])?;
        size = size.saturating_add(u64::try_from(n).unwrap_or(0));
    }
    Ok(size)
}

fn refuse_bad_source(source: &Path) -> AppResult<()> {
    let source_meta = fs::symlink_metadata(source).map_err(|err| source_missing(source, &err))?;
    if source_meta.file_type().is_symlink() {
        return Err(symlink_refused(source));
    }
    if source_meta.is_dir() {
        Ok(())
    } else {
        Err(AppError::NotFound {
            entity: "unpacked_attachment",
            id: source.display().to_string(),
        })
    }
}

fn dest_under_repo(repo_root: &Path, target: &Path) -> AppResult<PathBuf> {
    let mut cursor = repo_root.to_path_buf();
    for part in target.components() {
        match part {
            Component::Normal(name) => {
                cursor.push(name);
                if is_link(&cursor) {
                    return Err(AppError::Validation(LINK_MSG.into()));
                }
            }
            Component::CurDir => {}
            _ => {
                return Err(AppError::Validation(
                    "target must be relative to the repo".into(),
                ));
            }
        }
    }
    Ok(cursor)
}

fn copy_new_folder(source: &Path, dest: &Path) -> AppResult<CopySummary> {
    let parent = dest.parent().unwrap_or(dest);
    fs::create_dir_all(parent).map_err(|err| {
        AppError::Runtime(format!("create copy parent {}: {err}", parent.display()))
    })?;
    let temp = temp_file(parent);
    let filled = (|| {
        fs::create_dir(&temp).map_err(|err| {
            AppError::Runtime(format!("create copy temp {}: {err}", temp.display()))
        })?;
        let mut summary = CopySummary { files: 0, bytes: 0 };
        copy_dir(source, &temp, &mut summary)?;
        fs::rename(&temp, dest).map_err(|err| {
            AppError::Runtime(format!("rename copy dest {}: {err}", dest.display()))
        })?;
        Ok(summary)
    })();
    if filled.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    filled
}

fn copy_overwrite(source: &Path, dest: &Path) -> AppResult<CopySummary> {
    if dest_exists(dest) && !dest.is_dir() {
        return Err(AppError::Validation(EXISTS_MSG.into()));
    }
    fs::create_dir_all(dest)
        .map_err(|err| AppError::Runtime(format!("create copy dest {}: {err}", dest.display())))?;
    let mut summary = CopySummary { files: 0, bytes: 0 };
    copy_dir(source, dest, &mut summary)?;
    Ok(summary)
}

fn copy_dir(source: &Path, dest: &Path, summary: &mut CopySummary) -> AppResult<()> {
    let entries = fs::read_dir(source)
        .map_err(|err| AppError::Runtime(format!("read unpack dir {}: {err}", source.display())))?;
    for entry in entries {
        let entry = entry.map_err(|err| AppError::Runtime(format!("read unpack entry: {err}")))?;
        refuse_git_name(&entry.file_name())?;
        copy_entry(&entry.path(), &dest.join(entry.file_name()), summary)?;
    }
    Ok(())
}

fn copy_entry(from: &Path, to: &Path, summary: &mut CopySummary) -> AppResult<()> {
    let meta = fs::symlink_metadata(from)
        .map_err(|err| AppError::Runtime(format!("stat unpack entry {}: {err}", from.display())))?;
    if meta.file_type().is_symlink() {
        return Err(symlink_refused(from));
    }
    refuse_dest_link(to)?;
    if meta.is_dir() {
        if dest_exists(to) && !to.is_dir() {
            return Err(AppError::Validation(EXISTS_MSG.into()));
        }
        fs::create_dir_all(to)
            .map_err(|err| AppError::Runtime(format!("create copy dir {}: {err}", to.display())))?;
        return copy_dir(from, to, summary);
    }
    if meta.is_file() {
        let bytes = write_via_temp(from, to)?;
        summary.files = summary.files.saturating_add(1);
        summary.bytes = summary.bytes.saturating_add(bytes);
        return Ok(());
    }
    Err(AppError::Validation(format!(
        "refusing non-regular file {}",
        from.display()
    )))
}

fn write_via_temp(from: &Path, to: &Path) -> AppResult<u64> {
    if dest_exists(to) && to.is_dir() {
        return Err(AppError::Validation(EXISTS_MSG.into()));
    }
    let parent = to.parent().unwrap_or(to);
    let temp = temp_file(parent);
    match copy_bytes(from, &temp) {
        Ok(bytes) => {
            finish_file(&temp, to)?;
            Ok(bytes)
        }
        Err(err) => {
            let _ = fs::remove_file(&temp);
            Err(err)
        }
    }
}

fn copy_bytes(from: &Path, temp: &Path) -> AppResult<u64> {
    use std::io::Write;
    let mut output =
        File::create(temp).map_err(|err| AppError::Runtime(format!("create copy temp: {err}")))?;
    let size = for_each_chunk(from, |chunk| {
        output
            .write_all(chunk)
            .map_err(|err| AppError::Runtime(format!("write copy temp: {err}")))
    })?;
    output
        .sync_all()
        .map_err(|err| AppError::Runtime(format!("sync copy temp: {err}")))?;
    Ok(size)
}

fn finish_file(temp: &Path, dest: &Path) -> AppResult<()> {
    if dest_exists(dest) && dest.is_file() {
        fs::remove_file(dest).map_err(|err| {
            let _ = fs::remove_file(temp);
            AppError::Runtime(format!("replace copy dest {}: {err}", dest.display()))
        })?;
    }
    if let Err(err) = fs::rename(temp, dest) {
        let _ = fs::remove_file(temp);
        return Err(AppError::Runtime(format!(
            "rename copy dest {}: {err}",
            dest.display()
        )));
    }
    Ok(())
}

pub(crate) fn validate_file_name(file: &str) -> AppResult<()> {
    let bad = file.is_empty()
        || file == "."
        || file == ".."
        || file.contains('/')
        || file.contains('\\')
        || file.contains('\0');
    if bad {
        Err(AppError::Validation(
            "attachment file name must not contain path separators".into(),
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn validate_sha256(sha256: &str) -> AppResult<()> {
    let valid = sha256.len() == 64
        && sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase());
    if valid {
        Ok(())
    } else {
        Err(AppError::Validation(
            "attachment hash must be 64 lowercase hex characters".into(),
        ))
    }
}

pub(crate) fn store_temp_path(dir: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    dir.join(format!(".tmp-{nanos}"))
}

fn temp_file(dir: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(".tmp-copy-{nanos}-{seq}"))
}

fn dest_exists(dest: &Path) -> bool {
    fs::symlink_metadata(dest).is_ok()
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

fn refuse_dest_link(path: &Path) -> AppResult<()> {
    if is_link(path) {
        Err(AppError::Validation(LINK_MSG.into()))
    } else {
        Ok(())
    }
}

fn refuse_git_name(name: &std::ffi::OsStr) -> AppResult<()> {
    if name.to_string_lossy().eq_ignore_ascii_case(".git") {
        Err(AppError::Validation(
            "refusing .git in unpacked attachment".into(),
        ))
    } else {
        Ok(())
    }
}

fn source_missing(source: &Path, err: &std::io::Error) -> AppError {
    match err.kind() {
        std::io::ErrorKind::NotFound => AppError::NotFound {
            entity: "unpacked_attachment",
            id: source.display().to_string(),
        },
        _ => AppError::Runtime(format!("stat unpack dir {}: {err}", source.display())),
    }
}

fn symlink_refused(path: &Path) -> AppError {
    AppError::Validation(format!("refusing symlink {}", path.display()))
}
