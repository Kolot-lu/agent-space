//! Models tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// `list_models` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListModelsArgs {
    /// Optional provider id; omit to list every known provider.
    #[serde(default)]
    pub provider: Option<String>,
    /// When true, refresh the catalog from the provider first.
    #[serde(default)]
    pub refresh: bool,
}

/// One side of project/global model defaults.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ModelChoiceArgs {
    /// Provider id.
    pub provider: String,
    /// Model id from `list_models` (or that id without its `[...]` options).
    pub model: String,
    /// Optional reasoning effort, one of the model's `efforts=[...]` in `list_models`.
    #[serde(default)]
    pub reasoning_effort: Option<String>,
}

/// Coordinator and worker defaults for `set_project_models`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ModelDefaultsArgs {
    /// Coordinator default model.
    pub coordinator: ModelChoiceArgs,
    /// Worker default model.
    pub worker: ModelChoiceArgs,
}

/// `set_project_models` arguments (`defaults: null` clears the project override).
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetProjectModelsArgs {
    /// New project defaults, or null/omit to clear back to global.
    #[serde(default)]
    pub defaults: Option<ModelDefaultsArgs>,
}

/// `set_role_model` arguments (model required to set; `remove: true` clears the override).
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetRoleModelArgs {
    /// Role name.
    pub role: String,
    /// Provider id (required when setting a model).
    #[serde(default)]
    pub provider: Option<String>,
    /// Model id from `list_models` (or that id without its `[...]` options);
    /// required unless `remove` is true.
    #[serde(default)]
    pub model: Option<String>,
    /// Optional reasoning effort, one of the model's `efforts=[...]` in `list_models`.
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    /// When true, remove the role override. Mutually exclusive with provider/model/effort.
    #[serde(default)]
    pub remove: bool,
}
