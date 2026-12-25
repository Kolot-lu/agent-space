import type { JSX } from "nsh";
import { Scroll, Text, View, cleanup } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import type { ModelChoice, ModelSettings, ProjectId } from "../../generated";

type Flag<T> = {
  set: (value: T) => void;
};

/**
 * Marks loading, clears `error`, runs `task`, then clears loading unless the owner is gone.
 * Call from an effect so the cleanup stays with that effect.
 */
export function finishWhenMounted(
  loading: Flag<boolean>,
  error: Flag<string | null>,
  task: (isAlive: () => boolean) => Promise<void>,
): void {
  let alive = true;
  cleanup(() => {
    alive = false;
  });
  // Starts after the reactive run that called it: no signal is written inside that run.
  queueMicrotask(() => {
    if (!alive) {
      return;
    }
    loading.set(true);
    error.set(null);
    void task(() => alive).finally(() => {
      if (alive) {
        loading.set(false);
      }
    });
  });
}

/** Records a load failure only while the screen effect is still mounted. */
export function setLoadErrorIfAlive(
  isAlive: () => boolean,
  error: Flag<string | null>,
  caught: unknown,
): void {
  if (isAlive()) {
    error.set(errorMessage(caught));
  }
}

/**
 * Refetches model settings whenever the daemon reports a change for `project` (`null`: global
 * defaults). Call inside an effect; unsubscribes on cleanup. A failed refetch keeps what is shown.
 */
export function refetchOnModelSettingsChange(
  client: DaemonClient,
  project: ProjectId | null,
  load: (project: ProjectId | null) => Promise<ModelSettings>,
  apply: (next: ModelSettings) => void,
): void {
  const unsubscribe = client.subscribe((event) => {
    if (
      event.type !== "model_settings_changed" ||
      (event.project ?? null) !== project
    ) {
      return;
    }
    load(project).then(apply, () => undefined);
  });
  cleanup(unsubscribe);
}

/** True when settings finished loading with coordinator and worker drafts ready. */
export function settingsScreenReady(input: {
  readonly loading: boolean;
  readonly settings: ModelSettings | null;
  readonly coordinator: ModelChoice | null;
  readonly worker: ModelChoice | null;
  readonly loadError: string | null;
}): boolean {
  return (
    !input.loading &&
    input.settings != null &&
    input.coordinator != null &&
    input.worker != null &&
    (input.loadError == null || input.loadError === "")
  );
}

/** Reads settings-screen signals and reports whether the body can render. */
export function settingsReadyFrom(signals: {
  readonly loading: () => boolean;
  readonly settings: () => ModelSettings | null;
  readonly coordinator: () => ModelChoice | null;
  readonly worker: () => ModelChoice | null;
  readonly loadError: () => string | null;
}): boolean {
  return settingsScreenReady({
    loading: signals.loading(),
    settings: signals.settings(),
    coordinator: signals.coordinator(),
    worker: signals.worker(),
    loadError: signals.loadError(),
  });
}

export type SettingsPageProps = {
  readonly testID: string;
  readonly title: string;
  readonly titleTestID: string;
  readonly subtitle: string;
  readonly children?: JSX.Element;
};

/**
 * Shared column for model settings: title, subtitle, then the page body.
 */
export function SettingsPage(props: SettingsPageProps) {
  return (
    <View testID={props.testID} class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-6">
        <View class="w-full max-w-[860px] gap-4">
          <View class="gap-1">
            <Text
              testID={props.titleTestID}
              class="text-[20px] leading-[26px] font-semibold text-foreground"
            >
              {props.title}
            </Text>
            <Text class="text-[13px] leading-[18px] text-muted-foreground">
              {props.subtitle}
            </Text>
          </View>
          {props.children}
        </View>
      </Scroll>
    </View>
  );
}
