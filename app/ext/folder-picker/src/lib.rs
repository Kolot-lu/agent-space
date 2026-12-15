//! Native folder picker for Kolot Agent Space (`nsh.json` `"dependencies"`).
//! TSX imports `FolderPicker` from `folder-picker`.

use nsh_core::{
    file_dialog::{FileFilter, OpenDialog},
    prelude::*,
};

/// Native folder and image-file dialogs for Kolot Agent Space.
#[module]
pub struct FolderPicker;

#[module]
impl FolderPicker {
    /// Opens a native folder dialog and returns the chosen path, or `null` when cancelled.
    ///
    /// # Rust
    ///
    /// Uses [`pick_paths`] with [`OpenDialog::folders`]. Dialog errors reject the Promise.
    pub async fn pick_folder(title: Option<String>) -> Result<Option<String>, String> {
        pick_folder_path(title).await
    }

    /// Opens a native file dialog for PNG/JPEG icons; returns the path or `null` when cancelled.
    ///
    /// # Rust
    ///
    /// Uses [`pick_paths`] with [`OpenDialog::files`] and a PNG/JPG filter.
    pub async fn pick_image_file(title: Option<String>) -> Result<Option<String>, String> {
        pick_image_path(title).await
    }
}

/// What the nshm exports to TSX, imported from `folder-picker`.
#[native_module("folder-picker")]
fn native(registry: &mut Registry) {
    registry.module::<FolderPicker>();
}

async fn pick_folder_path(title: Option<String>) -> Result<Option<String>, String> {
    let mut dialog = OpenDialog::folders();
    if let Some(title) = title {
        dialog = dialog.title(title);
    }
    first_picked_path(dialog).await
}

async fn pick_image_path(title: Option<String>) -> Result<Option<String>, String> {
    let mut dialog = OpenDialog::files().filter(FileFilter::new("PNG or JPG", ["png", "jpg", "jpeg"]));
    if let Some(title) = title {
        dialog = dialog.title(title);
    }
    first_picked_path(dialog).await
}

async fn first_picked_path(dialog: OpenDialog) -> Result<Option<String>, String> {
    match pick_paths(dialog).await {
        Ok(Some(paths)) => Ok(paths
            .into_iter()
            .next()
            .map(|path| path.to_string_lossy().into_owned())),
        Ok(None) => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::pick_folder_path;
    use nsh_core::{
        file_dialog::{FileRequest, OpenDialog},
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

        app.on_pick_paths(Vec::new())?;
        app.press("id:pick")?;
        app.wait_for("cancelled")?;

        let project = if cfg!(windows) {
            r"C:\projects\demo"
        } else {
            "/projects/demo"
        };
        app.on_pick_paths(vec![project.into()])?;
        app.press("id:pick")?;
        app.wait_for(project)?;

        let requests = app.screen().file_requests();
        assert_eq!(requests.len(), 2);
        let expected = OpenDialog::folders().title("Open project");
        assert_eq!(requests[0], FileRequest::OpenDialog(expected.clone()));
        assert_eq!(requests[1], FileRequest::OpenDialog(expected));
        Ok(())
    }
}
