import { signal } from "nsh";
import type { DaemonClient } from "../../api/client";
import { getDoctorReport } from "../../api/doctor";
import { errorMessage } from "../../api/errors";
import {
  getModelSettings,
  listModels,
  listProviders,
} from "../../api/settings";
import { visibleProviders } from "../../dev-mode";
import { isProviderReady } from "../doctor/status";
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
 */
export function coordinatorProviders(
  providers: readonly ProviderInfo[],
): ProviderInfo[] {
  return providers.filter((provider) => provider.supports_mcp);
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
  readonly isReady: (provider: string) => boolean;
  readonly loadProviders: () => Promise<readonly ProviderInfo[]>;
  readonly loadModels: (provider: string) => Promise<readonly ModelOption[]>;
  readonly loadSettings: (project: ProjectId | null) => Promise<ModelSettings>;
  readonly loadReadiness: () => Promise<void>;
};

/**
 * Per-screen cache of providers and models. Call once from the screen that owns it.
 */
export function createModelCatalog(client: DaemonClient): ModelCatalog {
  const providers = signal<ProviderInfo[] | null>(null);
  const loading = signal(false);
  const error = signal<string | null>(null);
  const models = signal<Readonly<Record<string, ModelOption[]>>>({});
  const modelErrors = signal<Readonly<Record<string, string>>>({});
  const readyIds = signal<ReadonlySet<string> | null>(null);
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
      const list = visibleProviders(await listProviders(client));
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
      const list = await listModels(client, provider);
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
    return getModelSettings(client, project);
  }

  async function loadReadiness(): Promise<void> {
    try {
      const report = await getDoctorReport(client);
      readyIds.set(
        new Set(
          report.providers
            .filter((check) => isProviderReady(check))
            .map((check) => check.provider),
        ),
      );
    } catch {
      readyIds.set(null);
    }
  }

  function isReady(provider: string): boolean {
    const ready = readyIds();
    if (ready == null) {
      return true;
    }
    return ready.has(provider);
  }

  return {
    providers,
    loading,
    error,
    modelsFor: (provider) => models()[provider] ?? null,
    modelsError: (provider) => modelErrors()[provider] ?? null,
    isReady,
    loadProviders,
    loadModels,
    loadSettings,
    loadReadiness,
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
