import { Text, View, cleanup, effect, signal, untracked } from "nsh";
import {
  errorMessage,
  resolveModel,
  spawnAgent,
  type DaemonClient,
} from "../../api";
import type { Agent, ModelChoice, ProjectId } from "../../generated";
import { AppDialog } from "../../ui";
import {
  ProviderBlockedBanner,
  ProviderSignInDialog,
  type ProviderSetupStore,
} from "../providers";
import { copyChoice, createModelCatalog } from "../settings";
import { NewAgentFields, NewAgentFooter, DEFAULT_PERMISSION_MODE } from "./new-agent-fields";
import {
  ROLE_NAME_PATTERN,
  ROLE_RESOLVE_DEBOUNCE_MS,
  hasNewAgentFieldErrors,
  toNewAgent,
  validateNewAgent,
} from "./new-agent-form";

export type NewAgentSheetProps = {
  readonly open: boolean;
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly existingNames: readonly string[];
  readonly onOpenChange: (open: boolean) => void;
  readonly onCreated: (agent: Agent) => void;
  readonly onSetupProvider?: () => void;
  /** From the provider setup store; when omitted, every provider looks ready. */
  readonly isReady?: (provider: string) => boolean;
  /** Provider setup store: enables the inline sign-in sheet instead of the Providers screen. */
  readonly providerSetup?: ProviderSetupStore;
};

/**
 * Dialog to name a worker, pick a role/model/permissions, and spawn it.
 */
export function NewAgentSheet(props: NewAgentSheetProps) {
  const catalog = createModelCatalog(props.client);
  const name = signal("");
  const role = signal("");
  const choice = signal<ModelChoice | null>(null);
  const permissionMode = signal(DEFAULT_PERMISSION_MODE);
  const pickerTouched = signal(false);
  const submitted = signal(false);
  const submitting = signal(false);
  const submitError = signal<string | null>(null);
  const signInProvider = signal<string | null>(null);
  let resolveGen = 0;
  let applyingResolved = false;
  let debounceTimer: ReturnType<typeof setTimeout> | null = null;

  cleanup(() => {
    if (debounceTimer != null) {
      clearTimeout(debounceTimer);
    }
  });

  effect(() => {
    if (!props.open) {
      return;
    }
    untracked(() => {
      resetDraft();
    });
    void catalog.loadProviders();
  });

  function resetDraft(): void {
    name.set("");
    role.set("");
    choice.set(null);
    permissionMode.set(DEFAULT_PERMISSION_MODE);
    pickerTouched.set(false);
    submitted.set(false);
    submitting.set(false);
    submitError.set(null);
    signInProvider.set(null);
    resolveGen += 1;
  }

  function fieldErrors() {
    if (!submitted()) {
      return {};
    }
    return validateNewAgent({ name: name(), role: role() }, props.existingNames);
  }

  function close(): void {
    if (submitting()) {
      return;
    }
    props.onOpenChange(false);
  }

  function onRoleChange(value: string): void {
    role.set(value);
    scheduleResolve(value);
  }

  function scheduleResolve(raw: string): void {
    if (pickerTouched()) {
      return;
    }
    if (debounceTimer != null) {
      clearTimeout(debounceTimer);
    }
    debounceTimer = setTimeout(() => {
      debounceTimer = null;
      void applyResolvedRole(raw);
    }, ROLE_RESOLVE_DEBOUNCE_MS);
  }

  async function applyResolvedRole(raw: string): Promise<void> {
    if (pickerTouched()) {
      return;
    }
    const slug = raw.trim();
    if (!ROLE_NAME_PATTERN.test(slug)) {
      return;
    }
    const gen = ++resolveGen;
    try {
      const model = await resolveModel(props.client, props.project, slug, "worker");
      if (gen !== resolveGen || pickerTouched()) {
        return;
      }
      await catalog.loadModels(model.provider);
      if (gen !== resolveGen || pickerTouched()) {
        return;
      }
      setResolvedChoice(model);
    } catch (caught) {
      if (gen === resolveGen && !pickerTouched()) {
        submitError.set(errorMessage(caught));
      }
    }
  }

  /** Shows a daemon-resolved model without marking the picker as edited by the user. */
  function setResolvedChoice(model: ModelChoice): void {
    applyingResolved = true;
    choice.set(copyChoice(model));
    // Two hops: the picker reports its normalised value one microtask after this write.
    queueMicrotask(() =>
      queueMicrotask(() => {
        applyingResolved = false;
      }),
    );
  }

  function onModelChange(next: ModelChoice): void {
    choice.set(next);
    if (!applyingResolved) {
      pickerTouched.set(true);
    }
  }

  async function submit(): Promise<void> {
    submitted.set(true);
    submitError.set(null);
    const errors = validateNewAgent(
      { name: name(), role: role() },
      props.existingNames,
    );
    if (hasNewAgentFieldErrors(errors)) {
      return;
    }
    submitting.set(true);
    try {
      let model = choice();
      if (!pickerTouched() || model == null) {
        model = await resolveModel(
          props.client,
          props.project,
          role().trim(),
          "worker",
        );
        if (!pickerTouched()) {
          await catalog.loadModels(model.provider);
          setResolvedChoice(model);
        } else {
          model = choice();
        }
      }
      if (model == null) {
        submitError.set("Choose a model.");
        return;
      }
      const created = await spawnAgent(
        props.client,
        props.project,
        toNewAgent({
          name: name(),
          role: role(),
          model,
          permissionMode: permissionMode(),
        }),
      );
      props.onCreated(created);
      props.onOpenChange(false);
    } catch (caught) {
      submitError.set(errorMessage(caught));
    } finally {
      submitting.set(false);
    }
  }

  const providers = () => catalog.providers() ?? [];
  const blocked = () => {
    const provider = choice()?.provider;
    const store = props.providerSetup;
    if (provider == null || store == null || props.isReady == null || props.isReady(provider)) {
      return null;
    }
    return store.statusOf(provider) ?? { provider, state: "not_installed" as const, found: [] };
  };
  function setUp(): void {
    const provider = choice()?.provider ?? null;
    if (props.providerSetup != null && provider != null) {
      signInProvider.set(provider);
      return;
    }
    props.onSetupProvider?.();
  }
  const models = () => {
    const current = choice();
    if (current == null) {
      return null;
    }
    return catalog.modelsFor(current.provider);
  };

  return (
    <>
    <AppDialog
      open={props.open}
      animation="fade"
      accessibilityLabel="New agent"
      onOpenChange={({ open: next }) => {
        if (!next) {
          close();
        }
      }}
      class="m-auto w-[560px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="new-agent-sheet" class="gap-3 p-4">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          New agent
        </Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          Start a worker in this project. The model follows the role until you change it.
        </Text>
        <NewAgentFields
          name={name()}
          role={role()}
          nameError={fieldErrors().name}
          roleError={fieldErrors().role}
          model={choice()}
          providers={providers()}
          models={models()}
          permissionMode={permissionMode()}
          disabled={submitting()}
          onNameChange={(value) => name.set(value)}
          onRoleChange={onRoleChange}
          onRoleBlur={() => void applyResolvedRole(role())}
          onModelChange={onModelChange}
          onProviderChange={(provider) => void catalog.loadModels(provider)}
          isReady={props.isReady}
          onSetup={setUp}
          onPermissionModeChange={(mode) => permissionMode.set(mode)}
        />
        <If when={blocked() != null}>
          <ProviderBlockedBanner status={blocked()} onSetup={setUp} />
        </If>
        <NewAgentFooter
          submitting={submitting()}
          error={submitError()}
          onCancel={close}
          onCreate={() => void submit()}
        />
      </View>
    </AppDialog>
    <If when={props.providerSetup != null}>
      <ProviderSignInDialog
        open={signInProvider() != null}
        provider={signInProvider()}
        store={props.providerSetup!}
        onClose={() => signInProvider.set(null)}
      />
    </If>
    </>
  );
}
