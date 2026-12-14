//! In-memory [`ProjectAssets`](crate::ports::ProjectAssets) fake.

use crate::AppError;
use crate::ports::ProjectAssets;
use crate::testing::util::lock;
use kas_domain::ProjectId;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

/// In-memory project asset store for service tests.
#[derive(Default)]
pub struct FakeProjectAssets {
    icons: Mutex<HashMap<(ProjectId, String), Vec<u8>>>,
}

impl FakeProjectAssets {
    /// Empty asset store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts raw icon bytes for a project (test setup).
    pub fn insert(&self, project: ProjectId, file: impl Into<String>, bytes: Vec<u8>) {
        lock(&self.icons).insert((project, file.into()), bytes);
    }
}

#[async_trait::async_trait]
impl ProjectAssets for FakeProjectAssets {
    async fn save_icon(&self, project: ProjectId, source: &Path) -> crate::AppResult<String> {
        let bytes = std::fs::read(source)
            .map_err(|err| AppError::Validation(format!("cannot read icon source: {err}")))?;
        let file = "icon.png".to_owned();
        lock(&self.icons).insert((project, file.clone()), bytes);
        Ok(file)
    }

    async fn read_icon(&self, project: ProjectId, file: &str) -> crate::AppResult<Vec<u8>> {
        if file.is_empty() || file.contains('/') || file.contains('\\') {
            return Err(AppError::Validation("bad icon file name".into()));
        }
        lock(&self.icons)
            .get(&(project, file.to_owned()))
            .cloned()
            .ok_or_else(|| AppError::NotFound {
                entity: "project_icon",
                id: format!("{project}/{file}"),
            })
    }

    async fn remove_project_assets(&self, project: ProjectId) -> crate::AppResult<()> {
        let mut icons = lock(&self.icons);
        icons.retain(|(id, _), _| *id != project);
        Ok(())
    }
}
