import { effect, signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import { setProjectModels } from "../../api/settings";
import type { ModelChoice, ModelSettings, Project } from "../../generated";
import { Button, EmptyState, LoadingIndicator } from "../../ui";
import { choicesEqual, createModelCatalog } from "./model-catalog";
import { ProjectDefaultsCard } from "./project-defaults-card";
import { RoleOverrides } from "./role-overrides";
import {
  SettingsPage,
  finishWhenMounted,
  refetchOnModelSettingsChange,
  setLoadErrorIfAlive,
  settingsScreenReady,
} from "./settings-page";

export type ProjectAgentsSettingsProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly onSetupProvider?: () => void;
  /** From the provider setup store; when omitted, every provider looks ready. */
  readonly isReady?: (provider: string) => boolean;
};

/**
 * Project → Agents & roles: project defaults and per-role model overrides.
 */
export function ProjectAgentsSettings(props: ProjectAgentsSettingsProps) {
  const catalog = createModelCatalog(props.client);
  const settings = signal<ModelSettings | null>(null);
  const overriding = signal(false);
  const coordinator = signal<ModelChoice | null>(null);
  const worker = signal<ModelChoice | null>(null);
  const defaultsError = signal<string | null>(null);
  const saving = signal(false);
  const loading = signal(true);
  const loadError = signal<string | null>(null);

  effect(() => {
    const projectId = props.project.id;
    finishWhenMounted(loading, loadError, async (isAlive) => {
      try {
        const [, next] = await Promise.all([
          catalog.loadProviders(),
          catalog.loadSettings(projectId),
        ]);
        if (!isAlive()) {
          return;
        }
        applySettings(next);
        void warmModels(next);
      } catch (caught) {
        setLoadErrorIfAlive(isAlive, loadError, caught);
      }
    });
  });

  effect(() => {
    refetchOnModelSettingsChange(
      props.client,
      props.project.id,
      catalog.loadSettings,
      (next) => {
        applyRemoteSettings(next);
        void warmModels(next);
      },
    );
  });

  function applySettings(next: ModelSettings): void {
    settings.set(next);
    const defaults = next.project ?? next.global;
    coordinator.set(defaults.coordinator);
    worker.set(defaults.worker);
    if (next.project == null) {
      overriding.set(false);
    }
  }

  /** Refreshes roles always; keeps unsaved project-default drafts. */
  function applyRemoteSettings(next: ModelSettings): void {
    const keepDrafts = defaultsDraftDirty();
    settings.set(next);
    if (keepDrafts) {
      return;
    }
    const defaults = next.project ?? next.global;
    coordinator.set(defaults.coordinator);
    worker.set(defaults.worker);
    overriding.set(next.project != null);
  }

  function defaultsDraftDirty(): boolean {
    const current = settings();
    const coordDraft = coordinator();
    const workDraft = worker();
    if (current == null || coordDraft == null || workDraft == null) {
      return false;
    }
    if (overriding() && current.project == null) {
      return true;
    }
    const baseline = current.project ?? current.global;
    return (
      !choicesEqual(coordDraft, baseline.coordinator) ||
      !choicesEqual(workDraft, baseline.worker)
    );
  }

  async function warmModels(next: ModelSettings): Promise<void> {
    const providers = new Set<string>();
    providers.add(next.global.coordinator.provider);
    providers.add(next.global.worker.provider);
    if (next.project != null) {
      providers.add(next.project.coordinator.provider);
      providers.add(next.project.worker.provider);
    }
    for (const role of next.roles) {
      providers.add(role.model.provider);
    }
    for (const provider of providers) {
      await catalog.loadModels(provider);
    }
  }

  function beginOverride(): void {
    const current = settings();
    if (current == null) {
      return;
    }
    coordinator.set(current.global.coordinator);
    worker.set(current.global.worker);
    overriding.set(true);
    defaultsError.set(null);
    void catalog.loadModels(current.global.coordinator.provider);
    void catalog.loadModels(current.global.worker.provider);
  }

  async function saveDefaults(): Promise<void> {
    const coord = coordinator();
    const work = worker();
    if (coord == null || work == null) {
      return;
    }
    saving.set(true);
    defaultsError.set(null);
    try {
      const next = await setProjectModels(props.client, props.project.id, {
        coordinator: coord,
        worker: work,
      });
      applySettings(next);
    } catch (caught) {
      defaultsError.set(errorMessage(caught));
    } finally {
      saving.set(false);
    }
  }

  async function resetDefaults(): Promise<void> {
    saving.set(true);
    defaultsError.set(null);
    try {
      const next = await setProjectModels(props.client, props.project.id, null);
      applySettings(next);
    } catch (caught) {
      defaultsError.set(errorMessage(caught));
    } finally {
      saving.set(false);
    }
  }

  function rememberProvider(provider: string): void {
    void catalog.loadModels(provider);
  }

  function accept(
    draft: { set: (value: ModelChoice) => void },
    value: ModelChoice,
  ): void {
    draft.set(value);
    defaultsError.set(null);
  }

  return (
    <SettingsPage
      testID="project-agents-root"
      title="Agents & roles"
      titleTestID="project-agents-title"
      subtitle={`${props.project.name} · one agent per role, each in its own worktree`}
    >
      <If when={loading()}>
        <LoadingIndicator
          testID="project-agents-loading"
          label="Loading agents and roles"
        />
      </If>
      <If when={!loading() && loadError() != null && loadError() !== ""}>
        <EmptyState
          testID="project-agents-error"
          title="Could not load agents and roles"
          description={loadError() ?? ""}
          action={
            <Button
              label="Retry"
              testID="project-agents-retry"
              onPress={() => {
                loading.set(true);
                void catalog
                  .loadSettings(props.project.id)
                  .then((next) => {
                    applySettings(next);
                    return warmModels(next);
                  })
                  .catch((caught: unknown) => {
                    loadError.set(errorMessage(caught));
                  })
                  .finally(() => loading.set(false));
              }}
            />
          }
        />
      </If>
      <If when={ready()}>
        <ProjectDefaultsCard
          stored={settings()!.project ?? null}
          overriding={overriding()}
          coordinator={coordinator()}
          worker={worker()}
          coordinatorProviders={catalog.providers() ?? []}
          workerProviders={catalog.providers() ?? []}
          coordinatorModels={catalog.modelsFor(coordinator()!.provider)}
          workerModels={catalog.modelsFor(worker()!.provider)}
          error={defaultsError()}
          saving={saving()}
          onOverride={beginOverride}
          onCoordinatorChange={(value) => accept(coordinator, value)}
          onWorkerChange={(value) => accept(worker, value)}
          onProviderChange={rememberProvider}
          isReady={props.isReady}
          onSetup={props.onSetupProvider}
          onSave={() => {
            void saveDefaults();
          }}
          onReset={() => {
            void resetDefaults();
          }}
        />
        <RoleOverrides
          client={props.client}
          project={props.project}
          roles={settings()!.roles}
          providers={catalog.providers() ?? []}
          catalog={catalog}
          fallback={settings()!.global.worker}
          isReady={props.isReady}
          onSetup={props.onSetupProvider}
          onApplied={(next) => settings.set(next)}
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
