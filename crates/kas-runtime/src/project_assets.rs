//! Filesystem [`ProjectAssets`](kas_app::ProjectAssets) under `<data>/projects/<id>/`.

use crate::RuntimeError;
use image::imageops::{FilterType, crop_imm, resize};
use image::{ImageError, ImageFormat, ImageReader, Limits};
use kas_app::{AppError, AppResult, ProjectAssets};
use kas_domain::ProjectId;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

const MAX_ICON_BYTES: u64 = 5 * 1024 * 1024;
const MAX_ICON_DIMENSION: u32 = 4096;
const MAX_DECODE_ALLOC: u64 = 128 * 1024 * 1024;
const ICON_SIZE: u32 = 256;
const ICON_FILE: &str = "icon.png";

/// Project asset files rooted at `{data_dir}/projects/<id>/`.
pub struct FsProjectAssets {
    projects_root: PathBuf,
}

impl FsProjectAssets {
    /// Builds an assets root at `{data_dir}/projects`, creating the directory if needed.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when the directory cannot be created.
    pub fn new(data_dir: &Path) -> Result<Self, RuntimeError> {
        let projects_root = data_dir.join("projects");
        std::fs::create_dir_all(&projects_root).map_err(|source| {
            RuntimeError::io(
                format!("create projects assets root {}", projects_root.display()),
                source,
            )
        })?;
        Ok(Self { projects_root })
    }

    fn project_dir(&self, project: ProjectId) -> PathBuf {
        self.projects_root.join(project.to_string())
    }
}

#[async_trait::async_trait]
impl ProjectAssets for FsProjectAssets {
    async fn save_icon(&self, project: ProjectId, source: &Path) -> AppResult<String> {
        let projects_root = self.projects_root.clone();
        let source = source.to_path_buf();
        tokio::task::spawn_blocking(move || save_icon_blocking(&projects_root, project, &source))
            .await
            .map_err(|err| AppError::Runtime(format!("save icon join: {err}")))?
    }

    async fn read_icon(&self, project: ProjectId, file: &str) -> AppResult<Vec<u8>> {
        validate_file_name(file)?;
        let path = self.project_dir(project).join(file);
        tokio::fs::read(&path).await.map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                AppError::NotFound {
                    entity: "project_icon",
                    id: format!("{project}/{file}"),
                }
            } else {
                AppError::Runtime(format!("read icon {}: {err}", path.display()))
            }
        })
    }

    async fn remove_project_assets(&self, project: ProjectId) -> AppResult<()> {
        let dir = self.project_dir(project);
        match tokio::fs::remove_dir_all(&dir).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(AppError::Runtime(format!(
                "remove project assets {}: {err}",
                dir.display()
            ))),
        }
    }
}

fn save_icon_blocking(
    projects_root: &Path,
    project: ProjectId,
    source: &Path,
) -> AppResult<String> {
    let bytes = read_icon_bytes_capped(source)?;
    let png = decode_crop_resize_png(&bytes)?;
    let dir = projects_root.join(project.to_string());
    std::fs::create_dir_all(&dir).map_err(|err| {
        AppError::Runtime(format!("create project assets {}: {err}", dir.display()))
    })?;
    let final_path = dir.join(ICON_FILE);
    let temp_path = dir.join(format!(".{ICON_FILE}.tmp"));
    std::fs::write(&temp_path, &png).map_err(|err| {
        AppError::Runtime(format!("write temp icon {}: {err}", temp_path.display()))
    })?;
    if let Err(err) = std::fs::rename(&temp_path, &final_path) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::Runtime(format!(
            "replace icon {}: {err}",
            final_path.display()
        )));
    }
    Ok(ICON_FILE.to_owned())
}

fn read_icon_bytes_capped(source: &Path) -> AppResult<Vec<u8>> {
    let file = File::open(source).map_err(|err| {
        AppError::Validation(format!(
            "cannot read icon source {}: {err}",
            source.display()
        ))
    })?;
    let mut limited = file.take(MAX_ICON_BYTES.saturating_add(1));
    let mut bytes = Vec::new();
    limited.read_to_end(&mut bytes).map_err(|err| {
        AppError::Validation(format!(
            "cannot read icon source {}: {err}",
            source.display()
        ))
    })?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_ICON_BYTES {
        return Err(AppError::Validation(
            "icon image must be at most 5 MB".into(),
        ));
    }
    Ok(bytes)
}

fn decode_crop_resize_png(bytes: &[u8]) -> AppResult<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|err| AppError::Validation(format!("cannot inspect icon image: {err}")))?;
    let format = reader.format();
    if !matches!(format, Some(ImageFormat::Png | ImageFormat::Jpeg)) {
        return Err(AppError::Validation(
            "icon image must be PNG or JPEG".into(),
        ));
    }
    reader.limits(icon_decode_limits());
    let image = reader.decode().map_err(map_decode_error)?.into_rgba8();
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(AppError::Validation("icon image has zero size".into()));
    }
    let side = width.min(height);
    let x = (width - side) / 2;
    let y = (height - side) / 2;
    let cropped = crop_imm(&image, x, y, side, side).to_image();
    let resized = resize(&cropped, ICON_SIZE, ICON_SIZE, FilterType::Lanczos3);
    let mut out = Cursor::new(Vec::new());
    resized
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|err| AppError::Runtime(format!("encode icon png: {err}")))?;
    Ok(out.into_inner())
}

fn icon_decode_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_ICON_DIMENSION);
    limits.max_image_height = Some(MAX_ICON_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    limits
}

fn map_decode_error(err: ImageError) -> AppError {
    match err {
        ImageError::Limits(_) => AppError::Validation("icon image is too large".into()),
        other => AppError::Validation(format!("cannot decode icon image: {other}")),
    }
}

fn validate_file_name(file: &str) -> AppResult<()> {
    if file.is_empty() {
        return Err(AppError::Validation("icon file name is empty".into()));
    }
    let path = Path::new(file);
    if path
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
        || file.contains('/')
        || file.contains('\\')
    {
        return Err(AppError::Validation(
            "icon file name must not contain path separators".into(),
        ));
    }
    Ok(())
}
