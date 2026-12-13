import type {
  AgentKind,
  ModelChoice,
  ModelDefaults,
  ModelOption,
  ModelSettings,
  ProjectId,
  ProviderInfo,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Lists providers the daemon can start (`list_providers`).
 */
export async function listProviders(client: DaemonClient): Promise<ProviderInfo[]> {
  const outcome = await client.request({ type: "list_providers" });
  return expectOutput(outcome, "providers", "list_providers").providers;
}

/**
 * Lists models for one provider (`list_models`).
 */
export async function listModels(
  client: DaemonClient,
  provider: string,
): Promise<ModelOption[]> {
  const outcome = await client.request({ type: "list_models", provider });
  return expectOutput(outcome, "models", "list_models").models;
}

/**
 * Reads global defaults, and project defaults plus roles when `project` is set
 * (`get_model_settings`).
 */
export async function getModelSettings(
  client: DaemonClient,
  project: ProjectId | null,
): Promise<ModelSettings> {
  const outcome = await client.request({
    type: "get_model_settings",
    ...(project != null ? { project } : {}),
  });
  return expectOutput(outcome, "model_settings", "get_model_settings").settings;
}

/**
 * Replaces global coordinator and worker defaults (`set_global_models`).
 * Returns the fresh settings snapshot.
 */
export async function setGlobalModels(
  client: DaemonClient,
  defaults: ModelDefaults,
): Promise<ModelSettings> {
  const outcome = await client.request({ type: "set_global_models", defaults });
  return expectOutput(outcome, "model_settings", "set_global_models").settings;
}

/**
 * Sets or clears project defaults (`set_project_models`).
 * `defaults` null clears the override. Returns the fresh settings snapshot.
 */
export async function setProjectModels(
  client: DaemonClient,
  project: ProjectId,
  defaults: ModelDefaults | null,
): Promise<ModelSettings> {
  const outcome = await client.request({
    type: "set_project_models",
    project,
    ...(defaults != null ? { defaults } : {}),
  });
  return expectOutput(outcome, "model_settings", "set_project_models").settings;
}

/**
 * Sets or clears one role override (`set_role_model`).
 * `model` null removes the override. Returns the fresh settings snapshot.
 */
export async function setRoleModel(
  client: DaemonClient,
  project: ProjectId,
  role: string,
  model: ModelChoice | null,
): Promise<ModelSettings> {
  const outcome = await client.request({
    type: "set_role_model",
    project,
    role,
    ...(model != null ? { model } : {}),
  });
  return expectOutput(outcome, "model_settings", "set_role_model").settings;
}

/**
 * Resolves the model a new agent of `kind` would use (`resolve_model`).
 */
export async function resolveModel(
  client: DaemonClient,
  project: ProjectId,
  role: string,
  kind: AgentKind,
): Promise<ModelChoice> {
  const outcome = await client.request({
    type: "resolve_model",
    project,
    role,
    kind,
  });
  return expectOutput(outcome, "model", "resolve_model").model;
}
