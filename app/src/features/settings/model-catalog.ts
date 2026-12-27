import { signal } from "nsh";
import type { DaemonClient } from "../../api/client";
import { errorMessage } from "../../api/errors";
import {
  getModelSettings,
  listModels,
  listProviders,
} from "../../api/settings";
import { visibleProviders } from "../../dev-mode";
import type {
  ModelChoice,
  ModelDefaults,
  ModelOption,
  ModelSettings,
  ProjectId,
  ProviderInfo,
} from "../../generated";

/**
 * Providers that can host the coordinator (MCP required).
 * Prefer the full catalog in provider selects (Available + Coming soon);
 * use this only when a list must be MCP-capable outside a select.
 */
export function coordinatorProviders(
  providers: readonly ProviderInfo[],
): ProviderInfo[] {
  return providers.filter((provider) => provider.supports_mcp);
}

export type ModelOptionLabel = {
  readonly title: string;
  readonly detail?: string;
};

/**
 * Splits a Cursor-style `name[k=v,…]` id. Empty `[]` yields no params (never shown).
 */
export function splitModelId(id: string): {
  readonly base: string;
  readonly params: string | null;
} {
  const start = id.indexOf("[");
  const end = id.lastIndexOf("]");
  if (start < 0 || end <= start) {
    return { base: id, params: null };
  }
  const base = id.slice(0, start);
  const inner = id.slice(start + 1, end).trim();
  if (inner === "") {
    return { base, params: null };
  }
  return { base, params: inner };
}

/**
 * Human title for one model: `display_name` when set, else the id without brackets.
 * Never includes `[]`. `default` without a display name becomes "Default".
 */
export function modelPrimaryTitle(model: ModelOption): string {
  const named = model.display_name?.trim();
  if (named != null && named !== "") {
    return named;
  }
  const { base } = splitModelId(model.id);
  if (base === "default") {
    return "Default";
  }
  return base === "" ? model.id : base;
}

/**
 * Chip / summary label for a model id: catalog `display_name` when the id is listed,
 * otherwise the id with a trailing `[…]` options block removed.
 */
export function modelLabel(
  id: string,
  models: readonly ModelOption[] | null | undefined,
): string {
  const match = models?.find((model) => model.id === id);
  if (match != null) {
    return modelPrimaryTitle(match);
  }
  const { base } = splitModelId(id);
  return base === "" ? id : base;
}

/**
 * Labels for a model list: shared titles get a muted params detail (or short suffix).
 * The select value stays the model id.
 */
export function modelOptionLabels(
  models: readonly ModelOption[],
): ReadonlyMap<string, ModelOptionLabel> {
  const titles = models.map((model) => ({
    id: model.id,
    title: modelPrimaryTitle(model),
    params: splitModelId(model.id).params,
  }));
  const counts = new Map<string, number>();
  for (const row of titles) {
    counts.set(row.title, (counts.get(row.title) ?? 0) + 1);
  }
  const out = new Map<string, ModelOptionLabel>();
  for (const row of titles) {
    const shared = (counts.get(row.title) ?? 0) > 1;
    if (shared && row.params != null) {
      out.set(row.id, { title: row.title, detail: row.params });
    } else {
      out.set(row.id, { title: row.title });
    }
  }
  return out;
}

/**
 * Drops a reasoning effort the model does not list.
 * When `choice.model` is not in `models`, uses the first model.
 * An empty catalog leaves the choice unchanged.
 */
export function normalizeChoice(
  choice: ModelChoice,
  models: readonly ModelOption[],
): ModelChoice {
  if (models.length === 0) {
    return copyChoice(choice);
  }
  const match = models.find((item) => item.id === choice.model) ?? models[0];
  if (match == null) {
    return copyChoice(choice);
  }
  return choiceFor(choice.provider, match, choice.reasoning_effort);
}

/**
 * True when provider, model and effort match.
 */
export function choicesEqual(left: ModelChoice, right: ModelChoice): boolean {
  return (
    left.provider === right.provider &&
    left.model === right.model &&
    (left.reasoning_effort ?? "") === (right.reasoning_effort ?? "")
  );
}

/**
 * True when both coordinator and worker choices match.
 */
export function defaultsEqual(left: ModelDefaults, right: ModelDefaults): boolean {
  return (
    choicesEqual(left.coordinator, right.coordinator) &&
    choicesEqual(left.worker, right.worker)
  );
}

/**
 * `displayName · model` plus ` · effort` when the choice has one.
 */
export function formatModelSummary(
  choice: ModelChoice,
  displayName: string = choice.provider,
): string {
  const effort = choice.reasoning_effort;
  if (effort != null && effort !== "") {
    return `${displayName} · ${choice.model} · ${effort}`;
  }
  return `${displayName} · ${choice.model}`;
}

export type ModelCatalog = {
  readonly providers: () => readonly ProviderInfo[] | null;
  readonly loading: () => boolean;
  readonly error: () => string | null;
  readonly modelsFor: (provider: string) => readonly ModelOption[] | null;
  readonly modelsError: (provider: string) => string | null;
  readonly loadProviders: () => Promise<readonly ProviderInfo[]>;
  readonly loadModels: (provider: string) => Promise<readonly ModelOption[]>;
  readonly loadSettings: (project: ProjectId | null) => Promise<ModelSettings>;
};

/**
 * Per-screen cache of providers and models. Call once from the screen that owns it.
 * Provider readiness comes from the setup store, not from this catalog.
 * A screen that outlives its client passes a getter, so requests use the current one.
 */
export function createModelCatalog(source: DaemonClient | (() => DaemonClient)): ModelCatalog {
  const client = (): DaemonClient => (typeof source === "function" ? source() : source);
  const providers = signal<ProviderInfo[] | null>(null);
  const loading = signal(false);
  const error = signal<string | null>(null);
  const models = signal<Readonly<Record<string, ModelOption[]>>>({});
  const modelErrors = signal<Readonly<Record<string, string>>>({});
  let providersInflight: Promise<readonly ProviderInfo[]> | null = null;
  const modelsInflight = new Map<string, Promise<readonly ModelOption[]>>();

  async function loadProviders(): Promise<readonly ProviderInfo[]> {
    const cached = providers();
    if (cached != null) {
      return cached;
    }
    if (providersInflight != null) {
      return providersInflight;
    }
    loading.set(true);
    error.set(null);
    providersInflight = fetchProviders();
    try {
      return await providersInflight;
    } finally {
      providersInflight = null;
      loading.set(false);
    }
  }

  async function fetchProviders(): Promise<readonly ProviderInfo[]> {
    try {
      const list = visibleProviders(await listProviders(client()));
      providers.set(list);
      return list;
    } catch (caught) {
      error.set(errorMessage(caught));
      throw caught;
    }
  }

  async function loadModels(provider: string): Promise<readonly ModelOption[]> {
    const cached = models()[provider];
    if (cached != null) {
      return cached;
    }
    const pending = modelsInflight.get(provider);
    if (pending != null) {
      return pending;
    }
    const request = fetchModels(provider);
    modelsInflight.set(provider, request);
    try {
      return await request;
    } finally {
      modelsInflight.delete(provider);
    }
  }

  async function fetchModels(provider: string): Promise<readonly ModelOption[]> {
    try {
      const list = await listModels(client(), provider);
      models.set({ ...models(), [provider]: [...list] });
      const nextErrors = { ...modelErrors() };
      delete nextErrors[provider];
      modelErrors.set(nextErrors);
      return list;
    } catch (caught) {
      modelErrors.set({ ...modelErrors(), [provider]: errorMessage(caught) });
      throw caught;
    }
  }

  async function loadSettings(project: ProjectId | null): Promise<ModelSettings> {
    return getModelSettings(client(), project);
  }

  return {
    providers,
    loading,
    error,
    modelsFor: (provider) => models()[provider] ?? null,
    modelsError: (provider) => modelErrors()[provider] ?? null,
    loadProviders,
    loadModels,
    loadSettings,
  };
}

function choiceFor(
  provider: string,
  model: ModelOption,
  effort: string | undefined,
): ModelChoice {
  const next: ModelChoice = { provider, model: model.id };
  if (effort != null && effort !== "" && model.reasoning_efforts.includes(effort)) {
    next.reasoning_effort = effort;
  }
  return next;
}

/** Clones a wire model choice, including optional reasoning effort. */
export function copyChoice(choice: ModelChoice): ModelChoice {
  const next: ModelChoice = { provider: choice.provider, model: choice.model };
  if (choice.reasoning_effort != null && choice.reasoning_effort !== "") {
    next.reasoning_effort = choice.reasoning_effort;
  }
  return next;
}
