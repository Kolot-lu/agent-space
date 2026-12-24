//! Coordinator model catalog and settings tools.

use crate::format::{
    app_err, bad_args, format_model_catalog, format_model_settings, format_provider,
    map_app_result, text_err, text_lines_or_empty, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{parse_model_choice, parse_role_name, require_coord_caller};
use crate::tools::args::{
    ListModelsArgs, ModelChoiceArgs, ModelDefaultsArgs, SetProjectModelsArgs, SetRoleModelArgs,
};
use kas_app::ModelCatalogView;
use kas_domain::{ModelChoice, ModelDefaults, ProviderId, RoleName};

/// First line of a non-empty `list_models` result: how to pass what follows.
const MODEL_CATALOG_HINT: &str = "Pass `model` as one id below (or that id without its \
`[...]` options when only one variant has it). Pass `reasoning_effort` only from that model's efforts=[...]; \
omit it when none are listed.";

#[tool_router(router = models_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists providers with install / sign-in / version facts.
    #[tool(description = "List providers (id, installed, signed in, version)")]
    async fn list_providers(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let _caller = require_coord_caller(&ctx, &self.tokens)?;
        let providers = self.app.deps().connector.providers();
        let mut lines = Vec::with_capacity(providers.len());
        for info in &providers {
            let health = self.app.deps().connector.check(&info.id).await;
            lines.push(format_provider(info, &health));
        }
        Ok(text_lines_or_empty("(no providers)", lines))
    }

    /// Lists the model catalogue (optionally for one provider; optionally refresh).
    #[tool(
        description = "List models (provider?, refresh?) — read-only catalogue. Use these exact ids and efforts in set_role_model / set_project_models."
    )]
    async fn list_models(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ListModelsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let _caller = require_coord_caller(&ctx, &self.tokens)?;
        let providers = match args.provider.as_deref() {
            Some(raw) => vec![parse_provider_id(raw)?],
            None => self
                .app
                .deps()
                .connector
                .providers()
                .into_iter()
                .map(|info| info.id)
                .collect(),
        };
        let mut views = Vec::with_capacity(providers.len() + 1);
        for provider in providers {
            match load_catalog(&self.app, &provider, args.refresh).await {
                Ok(view) => views.push(format_model_catalog(&view)),
                Err(err) => return Ok(app_err(&err)),
            }
        }
        if !views.is_empty() {
            views.insert(0, MODEL_CATALOG_HINT.to_owned());
        }
        Ok(text_lines_or_empty("(no models)", views))
    }

    /// Project defaults, role overrides and resolved model per known role.
    #[tool(
        description = "Get model settings: project defaults, role overrides and resolved model per role"
    )]
    async fn get_model_settings(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        Ok(text_ok(settings_text(&self.app, caller.project_id)))
    }

    /// Sets or clears project-level coordinator/worker defaults.
    #[tool(description = "Set project model defaults (null clears back to global)")]
    async fn set_project_models(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SetProjectModelsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let defaults = match args.defaults {
            None => None,
            Some(value) => Some(parse_defaults(&value)?),
        };
        let requested = defaults.clone();
        Ok(map_app_result(
            self.app
                .settings()
                .set_project_defaults(caller.project_id, defaults)
                .await,
            |()| {
                let stored = self.app.settings().project_defaults(caller.project_id);
                let notes = match (requested, stored) {
                    (Some(asked), Some(saved)) => {
                        let mut notes = choice_notes(&asked.coordinator, &saved.coordinator);
                        notes.extend(choice_notes(&asked.worker, &saved.worker));
                        notes
                    }
                    _ => Vec::new(),
                };
                settings_reply(&self.app, caller.project_id, &notes)
            },
        ))
    }

    /// Creates or changes a role model ("Agents & roles"); use `remove` to clear.
    #[tool(
        description = "Creates or changes a role's model. To create a role on the project's worker model, pass the provider and model shown as `resolved worker` by `get_model_settings`. Take model ids and efforts from `list_models`; leave reasoning_effort out when the model lists none. Pass remove: true (without provider/model) to clear a role override."
    )]
    async fn set_role_model(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SetRoleModelArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let role = parse_role_name(&args.role)?;
        let choice = match parse_set_role_choice(&args) {
            Ok(choice) => choice,
            Err(message) => return Ok(text_err(message)),
        };
        let requested = choice.clone();
        Ok(map_app_result(
            self.app
                .settings()
                .set_role_override(caller.project_id, role.clone(), choice)
                .await,
            |()| {
                let stored = self.app.settings().role_override(caller.project_id, &role);
                let notes = match (requested, stored) {
                    (Some(asked), Some(saved)) => choice_notes(&asked, &saved),
                    _ => Vec::new(),
                };
                settings_reply(&self.app, caller.project_id, &notes)
            },
        ))
    }
}

fn parse_set_role_choice(args: &SetRoleModelArgs) -> Result<Option<ModelChoice>, String> {
    let model = args
        .model
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let has_model_fields =
        args.provider.is_some() || model.is_some() || args.reasoning_effort.is_some();
    if args.remove {
        if has_model_fields {
            return Err(
                "remove cannot be combined with provider, model, or reasoning_effort".into(),
            );
        }
        return Ok(None);
    }
    let model = model.ok_or_else(|| {
        "model is required (pass remove: true to clear a role override)".to_owned()
    })?;
    let provider = args
        .provider
        .as_deref()
        .ok_or_else(|| "provider is required when setting a role model".to_owned())?;
    parse_model_choice(provider, model, args.reasoning_effort.as_deref())
        .map(Some)
        .map_err(|err| err.to_string())
}

fn parse_defaults(args: &ModelDefaultsArgs) -> Result<ModelDefaults, McpError> {
    Ok(ModelDefaults {
        coordinator: parse_choice_args(&args.coordinator)?,
        worker: parse_choice_args(&args.worker)?,
    })
}

fn parse_choice_args(args: &ModelChoiceArgs) -> Result<ModelChoice, McpError> {
    parse_model_choice(
        &args.provider,
        &args.model,
        args.reasoning_effort.as_deref(),
    )
}

fn parse_provider_id(raw: &str) -> Result<ProviderId, McpError> {
    ProviderId::new(raw.trim()).map_err(|err| bad_args(err.to_string()))
}

/// Says what the settings service changed in a requested choice (alias resolved, effort dropped).
fn choice_notes(requested: &ModelChoice, stored: &ModelChoice) -> Vec<String> {
    let mut notes = Vec::new();
    if requested.model != stored.model {
        notes.push(format!(
            "note: model `{}` saved as `{}`",
            requested.model, stored.model
        ));
    }
    if let Some(effort) = &requested.reasoning_effort
        && stored.reasoning_effort.is_none()
    {
        notes.push(format!(
            "note: reasoning effort `{effort}` ignored: `{}` has no effort options",
            stored.model
        ));
    }
    notes
}

fn settings_reply(
    app: &crate::app::McpApp,
    project: kas_domain::ProjectId,
    notes: &[String],
) -> CallToolResult {
    let mut text = settings_text(app, project);
    for note in notes {
        text.push('\n');
        text.push_str(note);
    }
    text_ok(text)
}

fn settings_text(app: &crate::app::McpApp, project: kas_domain::ProjectId) -> String {
    let global = app.settings().global_defaults();
    let project_defaults = app.settings().project_defaults(project);
    let roles = app.settings().role_overrides(project);
    let resolved = resolved_for_roles(app, project, &roles);
    format_model_settings(&global, project_defaults.as_ref(), &roles, &resolved)
}

fn resolved_for_roles(
    app: &crate::app::McpApp,
    project: kas_domain::ProjectId,
    roles: &[(RoleName, ModelChoice)],
) -> Vec<(RoleName, ModelChoice)> {
    if roles.is_empty() {
        let mut out = Vec::new();
        if let Ok(role) = RoleName::new("coordinator") {
            out.push((
                role.clone(),
                app.settings().resolve(true, project, &role, None),
            ));
        }
        if let Ok(role) = RoleName::new("worker") {
            out.push((
                role.clone(),
                app.settings().resolve(false, project, &role, None),
            ));
        }
        return out;
    }
    roles
        .iter()
        .map(|(role, _)| {
            let for_coordinator = role.as_str().eq_ignore_ascii_case("coordinator")
                || role.as_str().eq_ignore_ascii_case("lead");
            (
                role.clone(),
                app.settings().resolve(for_coordinator, project, role, None),
            )
        })
        .collect()
}

async fn load_catalog(
    app: &crate::app::McpApp,
    provider: &ProviderId,
    refresh: bool,
) -> Result<ModelCatalogView, kas_app::AppError> {
    if refresh {
        app.model_catalog().refresh(provider).await
    } else {
        app.model_catalog().catalog(provider).await
    }
}
