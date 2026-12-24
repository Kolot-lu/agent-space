//! Native folder picker for Kolot Agent Space (`nsh.json` `"dependencies"`).
//! TSX imports `FolderPicker` from `folder-picker`.

use nsh_core::{
    file_dialog::{FileDialog, FileFilter},
    prelude::*,
};
use std::path::PathBuf;

mod files;
mod hash;

/// Native folder and image-file dialogs for Kolot Agent Space.
#[module]
pub struct FolderPicker;

#[module]
impl FolderPicker {
    /// Opens a native folder dialog and returns the chosen path, or `null` when cancelled.
    ///
    /// # Rust
    ///
    /// Uses [`file_dialog`] and `open_folder`. Dialog errors reject the Promise.
    pub async fn pick_folder(title: Option<String>) -> Result<Option<String>, String> {
        pick_folder_path(title).await
    }

    /// Opens a native file dialog for PNG/JPEG icons; returns the path or `null` when cancelled.
    ///
    /// # Rust
    ///
    /// Uses [`file_dialog`], a PNG/JPG filter and `open_file`.
    pub async fn pick_image_file(title: Option<String>) -> Result<Option<String>, String> {
        pick_image_path(title).await
    }

    /// Opens a native multi-select file dialog for any file type.
    ///
    /// Returns the chosen absolute paths, or an empty list when cancelled.
    ///
    /// # Rust
    ///
    /// Uses [`file_dialog`] and `open_files`.
    pub async fn pick_files(title: Option<String>) -> Result<Vec<String>, String> {
        pick_any_files(title).await
    }

    /// Lowercase hex SHA-256 of the file at `path`, read in 1 MiB blocks on a blocking thread.
    ///
    /// # Rust
    ///
    /// Runs [`hash::hash_file`] through [`files::off_thread`]; errors reject the Promise.
    pub async fn sha256_file(path: String) -> Result<String, String> {
        files::off_thread(move || hash::hash_file(&PathBuf::from(path))).await
    }

    /// Size of the file at `path` in bytes.
    ///
    /// # Rust
    ///
    /// Runs [`files::file_len`] through [`files::off_thread`].
    pub async fn file_size(path: String) -> Result<f64, String> {
        files::off_thread(move || files::file_len(&PathBuf::from(path)).map(|len| len as f64)).await
    }

    /// Reads up to `len` bytes (at most 1 MiB) at `offset` and returns them as base64.
    /// A read past the end is short or empty.
    ///
    /// # Rust
    ///
    /// Runs [`files::read_chunk`] through [`files::off_thread`].
    pub async fn read_file_chunk(path: String, offset: f64, len: f64) -> Result<String, String> {
        files::off_thread(move || files::read_chunk(&PathBuf::from(path), offset, len)).await
    }

    /// Writes base64 `data` at `offset`, creating the file when missing and never truncating it.
    ///
    /// # Rust
    ///
    /// Runs [`files::write_chunk`] through [`files::off_thread`].
    pub async fn write_file_chunk(path: String, offset: f64, data: String) -> Result<(), String> {
        files::off_thread(move || files::write_chunk(&PathBuf::from(path), offset, &data)).await
    }

    /// Moves `from` to `to`, replacing an existing file.
    ///
    /// # Rust
    ///
    /// Runs [`files::rename`] through [`files::off_thread`].
    pub async fn rename_file(from: String, to: String) -> Result<(), String> {
        files::off_thread(move || files::rename(&PathBuf::from(from), &PathBuf::from(to))).await
    }

    /// Deletes the file at `path`; a missing file is fine.
    ///
    /// # Rust
    ///
    /// Runs [`files::remove_if_exists`] through [`files::off_thread`].
    pub async fn remove_file(path: String) -> Result<(), String> {
        files::off_thread(move || files::remove_if_exists(&PathBuf::from(path))).await
    }

    /// Opens a native save dialog suggesting `default_name`; returns the chosen path or `null`
    /// when cancelled. The file is not created.
    ///
    /// # Rust
    ///
    /// Uses [`file_dialog`] with a file name and `save_file`.
    pub async fn pick_save_path(
        title: Option<String>,
        default_name: String,
    ) -> Result<Option<String>, String> {
        pick_save_file(title, default_name).await
    }
}

/// What the nshm exports to TSX, imported from `folder-picker`.
#[native_module("folder-picker")]
fn native(registry: &mut Registry) {
    registry.module::<FolderPicker>();
}

fn titled(title: Option<String>) -> FileDialog {
    match title {
        Some(title) => file_dialog().title(title),
        None => file_dialog(),
    }
}

fn lossy(path: std::path::PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

async fn pick_folder_path(title: Option<String>) -> Result<Option<String>, String> {
    titled(title).open_folder().await.map(|path| path.map(lossy))
}

async fn pick_image_path(title: Option<String>) -> Result<Option<String>, String> {
    titled(title)
        .filter(FileFilter::new("PNG or JPG", ["png", "jpg", "jpeg"]))
        .open_file()
        .await
        .map(|path| path.map(lossy))
}

async fn pick_any_files(title: Option<String>) -> Result<Vec<String>, String> {
    titled(title)
        .open_files()
        .await
        .map(|paths| paths.into_iter().map(lossy).collect())
}

async fn pick_save_file(
    title: Option<String>,
    default_name: String,
) -> Result<Option<String>, String> {
    titled(title)
        .file_name(default_name)
        .save_file()
        .await
        .map(|path| path.map(lossy))
}

#[cfg(test)]
mod tests {
    use super::{pick_any_files, pick_folder_path};
    use nsh_core::{
        file_dialog::{FileRequest, OpenDialogKind},
        prelude::*,
    };
    use nsh_engine::EngineConfig;
    use nsh_testing::{Headless, windowed_root};

    /// Presses "Pick" and shows the folder path, `cancelled`, or `unavailable`.
    #[component]
    fn Harness() -> impl IntoElement {
        let shown = signal(SharedString::from("idle"));
        view()
            .child(text(move || shown.get()))
            .child(text("Pick").test_id("pick").on_press(move |_: &()| {
                spawn(async move {
                    match pick_folder_path(Some("Open project".into())).await {
                        Ok(Some(path)) => shown.set(path.into()),
                        Ok(None) => shown.set("cancelled".into()),
                        Err(_) => shown.set("unavailable".into()),
                    }
                });
            }))
    }

    #[test]
    fn pick_folder_returns_path_or_cancel() -> Result<(), String> {
        let mut app = Headless::start(EngineConfig::new(windowed_root::<Harness>()))
            .map_err(|error| error.to_string())?;
        app.first_render()?;

        app.press("id:pick")?;
        app.wait_for("unavailable")?;
        assert!(app.screen().file_requests().is_empty());

        app.on_open_dialog(Vec::new())?;
        app.press("id:pick")?;
        app.wait_for("cancelled")?;

        let project = if cfg!(windows) {
            r"C:\projects\demo"
        } else {
            "/projects/demo"
        };
        app.on_open_dialog(vec![project.into()])?;
        app.press("id:pick")?;
        app.wait_for(project)?;

        let requests = app.screen().file_requests();
        assert_eq!(requests.len(), 2);
        for request in requests {
            let FileRequest::OpenDialog(dialog) = request else {
                return Err(format!("unexpected request {request:?}"));
            };
            assert_eq!(dialog.kind, OpenDialogKind::Folders);
            assert!(!dialog.multiple);
            assert_eq!(dialog.title.as_deref(), Some("Open project"));
        }
        Ok(())
    }

    /// Presses "Pick files" and shows joined paths, `cancelled`, or `unavailable`.
    #[component]
    fn FilesHarness() -> impl IntoElement {
        let shown = signal(SharedString::from("idle"));
        view().child(text(move || shown.get())).child(
            text("Pick files")
                .test_id("pick-files")
                .on_press(move |_: &()| {
                    spawn(async move {
                        match pick_any_files(Some("Attach files".into())).await {
                            Ok(paths) if paths.is_empty() => shown.set("cancelled".into()),
                            Ok(paths) => shown.set(paths.join("|").into()),
                            Err(_) => shown.set("unavailable".into()),
                        }
                    });
                }),
        )
    }

    #[test]
    fn pick_files_returns_paths_or_cancel() -> Result<(), String> {
        let mut app = Headless::start(EngineConfig::new(windowed_root::<FilesHarness>()))
            .map_err(|error| error.to_string())?;
        app.first_render()?;

        app.press("id:pick-files")?;
        app.wait_for("unavailable")?;
        assert!(app.screen().file_requests().is_empty());

        app.on_open_dialog(Vec::new())?;
        app.press("id:pick-files")?;
        app.wait_for("cancelled")?;

        let first = if cfg!(windows) {
            r"C:\shots\checkout-422.png"
        } else {
            "/shots/checkout-422.png"
        };
        let second = if cfg!(windows) {
            r"C:\shots\error.log"
        } else {
            "/shots/error.log"
        };
        app.on_open_dialog(vec![first.into(), second.into()])?;
        app.press("id:pick-files")?;
        app.wait_for(&format!("{first}|{second}"))?;

        let requests = app.screen().file_requests();
        assert_eq!(requests.len(), 2);
        for request in requests {
            let FileRequest::OpenDialog(dialog) = request else {
                return Err(format!("unexpected request {request:?}"));
            };
            assert_eq!(dialog.kind, OpenDialogKind::Files);
            assert!(dialog.multiple);
            assert_eq!(dialog.title.as_deref(), Some("Attach files"));
        }
        Ok(())
    }
}
