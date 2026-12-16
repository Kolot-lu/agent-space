import { effect, signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import { setGlobalModels } from "../../api/settings";
import type { ModelChoice, ModelSettings } from "../../generated";
import { Button, EmptyState, LoadingIndicator } from "../../ui";
import { choicesEqual, createModelCatalog } from "./model-catalog";
import { ModelDefaultsCard } from "./model-defaults-card";
import {
  SettingsPage,
  finishWhenMounted,
  refetchOnModelSettingsChange,
  setLoadErrorIfAlive,
  settingsScreenReady,
} from "./settings-page";

export type ModelsSettingsScreenProps = {
  readonly client: DaemonClient;
  readonly onSetupProvider?: () => void;
  /** From the provider setup store; when omitted, every provider looks ready. */
  readonly isReady?: (provider: string) => boolean;
};

/**
 * Settings → Models: global coordinator and worker defaults.
 */
export function ModelsSettingsScreen(props: ModelsSettingsScreenProps) {
  const catalog = createModelCatalog(props.client);
  const settings = signal<ModelSettings | null>(null);
  const coordinator = signal<ModelChoice | null>(null);
  const worker = signal<ModelChoice | null>(null);
  const coordinatorError = signal<string | null>(null);
  const workerError = signal<string | null>(null);
  const saving = signal<"coordinator" | "worker" | null>(null);
  const loading = signal(true);
  const loadError = signal<string | null>(null);

  effect(() => {
    finishWhenMounted(loading, loadError, async (isAlive) => {
      try {
        const [, next] = await Promise.all([
          catalog.loadProviders(),
          catalog.loadSettings(null),
        ]);
        if (!isAlive()) {
          return;
        }
        applySettings(next, true);
        // Model catalogs load in the background; the picker shows its own placeholder.
        void catalog.loadModels(next.global.coordinator.provider);
        void catalog.loadModels(next.global.worker.provider);
      } catch (caught) {
        setLoadErrorIfAlive(isAlive, loadError, caught);
      }
    });
  });

  effect(() => {
    refetchOnModelSettingsChange(
      props.client,
      null,
      catalog.loadSettings,
      (next) => {
        applyRemoteSettings(next);
        void catalog.loadModels(next.global.coordinator.provider);
        void catalog.loadModels(next.global.worker.provider);
      },
    );
  });

  function applySettings(next: ModelSettings, resetDrafts: boolean): void {
    settings.set(next);
    if (resetDrafts) {
      coordinator.set(next.global.coordinator);
      worker.set(next.global.worker);
    }
  }

  /** Keeps unsaved picker drafts; always refreshes the stored baseline. */
  function applyRemoteSettings(next: ModelSettings): void {
    const current = settings();
    const coordDraft = coordinator();
    const workDraft = worker();
    const resetCoord =
      current == null ||
      coordDraft == null ||
      choicesEqual(coordDraft, current.global.coordinator);
    const resetWorker =
      current == null ||
      workDraft == null ||
      choicesEqual(workDraft, current.global.worker);
    settings.set(next);
    if (resetCoord) {
      coordinator.set(next.global.coordinator);
    }
    if (resetWorker) {
      worker.set(next.global.worker);
    }
  }

  async function saveCoordinator(): Promise<void> {
    const current = settings();
    const draft = coordinator();
    if (current == null || draft == null) {
      return;
    }
    saving.set("coordinator");
    coordinatorError.set(null);
    try {
      const next = await setGlobalModels(props.client, {
        coordinator: draft,
        worker: current.global.worker,
      });
      settings.set(next);
      coordinator.set(next.global.coordinator);
    } catch (caught) {
      coordinatorError.set(errorMessage(caught));
    } finally {
      saving.set(null);
    }
  }

  async function saveWorker(): Promise<void> {
    const current = settings();
    const draft = worker();
    if (current == null || draft == null) {
      return;
    }
    saving.set("worker");
    workerError.set(null);
    try {
      const next = await setGlobalModels(props.client, {
        coordinator: current.global.coordinator,
        worker: draft,
      });
      settings.set(next);
      worker.set(next.global.worker);
    } catch (caught) {
      workerError.set(errorMessage(caught));
    } finally {
      saving.set(null);
    }
  }

  function reload(): void {
    loading.set(true);
    loadError.set(null);
    void Promise.all([catalog.loadProviders(), catalog.loadSettings(null)])
      .then(([, next]) => {
        applySettings(next, true);
        void catalog.loadModels(next.global.coordinator.provider);
        void catalog.loadModels(next.global.worker.provider);
        loading.set(false);
      })
      .catch((caught: unknown) => {
        loadError.set(errorMessage(caught));
        loading.set(false);
      });
  }

  function rememberProvider(provider: string): void {
    void catalog.loadModels(provider);
  }

  function accept(
    draft: { set: (value: ModelChoice) => void },
    error: { set: (value: string | null) => void },
    value: ModelChoice,
  ): void {
    draft.set(value);
    error.set(null);
  }

  return (
    <SettingsPage
      testID="models-settings-root"
      title="Models"
      titleTestID="models-settings-title"
      subtitle="Defaults for new projects. Each project and role can override them."
    >
      <If when={loading()}>
        <LoadingIndicator
          testID="models-settings-loading"
          label="Loading model settings"
        />
      </If>
      <If when={!loading() && loadError() != null && loadError() !== ""}>
        <EmptyState
          testID="models-settings-error"
          title="Could not load model settings"
          description={loadError() ?? ""}
          action={
            <Button label="Retry" testID="models-settings-retry" onPress={reload} />
          }
        />
      </If>
      <If when={ready()}>
        <ModelDefaultsCard
          title="Coordinator"
          subtitle="Plans, assigns, reviews · needs MCP"
          testID="global-coordinator"
          value={coordinator()!}
          saved={settings()!.global.coordinator}
          providers={catalog.providers() ?? []}
          models={catalog.modelsFor(coordinator()!.provider)}
          modelsError={catalog.modelsError(coordinator()!.provider)}
          error={coordinatorError()}
          saving={saving() === "coordinator"}
          onChange={(value) => accept(coordinator, coordinatorError, value)}
          onProviderChange={rememberProvider}
          isReady={props.isReady}
          onSetup={props.onSetupProvider}
          onSave={() => {
            void saveCoordinator();
          }}
        />
        <ModelDefaultsCard
          title="Workers"
          subtitle="Write code in their own worktrees"
          testID="global-worker"
          value={worker()!}
          saved={settings()!.global.worker}
          providers={catalog.providers() ?? []}
          models={catalog.modelsFor(worker()!.provider)}
          modelsError={catalog.modelsError(worker()!.provider)}
          error={workerError()}
          saving={saving() === "worker"}
          onChange={(value) => accept(worker, workerError, value)}
          onProviderChange={rememberProvider}
          isReady={props.isReady}
          onSetup={props.onSetupProvider}
          onSave={() => {
            void saveWorker();
          }}
        />
      </If>
    </SettingsPage>
  );

  function ready(): boolean {
    return settingsScreenReady({
      loading: loading(),
      settings: settings(),
      coordinator: coordinator(),
      worker: worker(),
      loadError: loadError(),
    });
  }
}
