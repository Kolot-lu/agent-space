import { Text, View, effect, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { ResourcesStorageSummary } from "../storage";
import { Toast, loadWhen } from "../../ui";
import type { CommandsStore } from "../commands";
import { DeviceProfileCard } from "./device-profile-card";
import { customLimitFields } from "./resources-copy";
import { ResourcesLimitsCard } from "./resources-limits-card";
import { SessionPolicyCard } from "./session-policy-card";
import { BackgroundServiceCard, type BackgroundServiceCardProps } from "./background-service-card";
import { createResourcesProfileController } from "./resources-profile";
import { SettingsPage } from "./settings-page";
import {
  draftFromLimits,
  limitsFromResourcesDraft,
  resourcesDraftValid,
  validateResourcesDraft,
  type ResourcesDraft,
} from "./resources-validation";

export type ResourcesSettingsProps = {
  readonly store: CommandsStore;
  readonly client?: DaemonClient;
  readonly projects?: readonly Project[] | null;
  readonly onOpenProjectStorage?: (project: Project) => void;
  /** The local KAS service (status, quit choice, Stop / Start). */
  readonly background?: BackgroundServiceCardProps;
};

/**
 * Settings › Resources: device profile, agent sessions, background service, storage summary,
 * and command limits.
 */
export function ResourcesSettings(props: ResourcesSettingsProps) {
  const store = props.store;
  const draft = signal<ResourcesDraft | null>(null);
  const baseline = signal<ResourcesDraft | null>(null);
  const saving = signal(false);
  const saveError = signal<string | null>(null);
  const profile = createResourcesProfileController({
    getClient: () => props.client ?? null,
    onLimits: (limits) => {
      store.limits.set(limits);
    },
  });

  loadWhen(
    () => props.client,
    () => {
      profile.bindEvents();
      return profile.reload();
    },
  );

  effect(() => {
    const limits = store.limits();
    if (limits == null || saving()) {
      return;
    }
    const next = draftFromLimits(limits);
    const current = draft();
    const base = baseline();
    const dirty =
      current != null && base != null && !draftsEqual(current, base);
    if (dirty) {
      return;
    }
    // Written after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (current == null || !draftsEqual(current, next)) {
        draft.set(next);
      }
      if (base == null || !draftsEqual(base, next)) {
        baseline.set(next);
      }
    });
  });

  const errors = () => {
    const value = draft();
    return value != null
      ? validateResourcesDraft(value)
      : { warnAt: null, actAt: null };
  };

  const custom = () => {
    const value = draft();
    const view = profile.view();
    if (value == null || view == null) {
      return {
        heavy: false,
        policy: false,
        warn: false,
        act: false,
        count: 0,
      };
    }
    return customLimitFields(view.limits_mode, value, view.auto_limits);
  };

  function patch(partial: Partial<ResourcesDraft>): void {
    const current = draft();
    if (current == null) {
      return;
    }
    draft.set({ ...current, ...partial });
    saveError.set(null);
  }

  async function save(): Promise<void> {
    const value = draft();
    const limits = store.limits();
    if (value == null || limits == null || !resourcesDraftValid(value)) {
      return;
    }
    saving.set(true);
    saveError.set(null);
    await store.setLimits(limitsFromResourcesDraft(value, limits));
    const failed = store.actionError();
    if (failed != null && failed !== "") {
      saveError.set(failed);
    } else {
      const next = store.limits();
      if (next != null) {
        const synced = draftFromLimits(next);
        draft.set(synced);
        baseline.set(synced);
      }
      if (props.client != null) {
        await profile.reload();
      }
    }
    saving.set(false);
  }

  return (
    <View class="flex-1 min-w-0 relative">
      <SettingsPage
        testID="resources-settings"
        title="Resources"
        titleTestID="resources-title"
        subtitle="Keep agents from freezing this machine. Heavy = Test, E2E and Build commands."
      >
        <If when={profile.loading() && profile.view() == null}>
          <Text
            testID="resources-profile-loading"
            class="text-[13px] text-muted-foreground"
          >
            Loading device…
          </Text>
        </If>
        <If when={profile.loadError() != null && profile.view() == null}>
          <Text
            testID="resources-profile-load-error"
            class="text-[13px] text-destructive"
          >
            {profile.loadError() ?? ""}
          </Text>
        </If>
        <If when={profile.view()}>
          {(view) => (
            <DeviceProfileCard view={view()} controller={profile} />
          )}
        </If>
        <If when={props.client}>
          {(client) => <SessionPolicyCard client={client()} />}
        </If>
        <If when={props.background}>
          {(background) => <BackgroundServiceCard {...background()} />}
        </If>
        <If when={props.client != null && (props.projects?.length ?? 0) > 0}>
          <ResourcesStorageSummary
            client={props.client!}
            projects={props.projects ?? []}
            onOpenProjectStorage={props.onOpenProjectStorage}
          />
        </If>
        <If when={draft() == null}>
          <Text
            testID="resources-loading"
            class="text-[13px] text-muted-foreground"
          >
            Loading limits…
          </Text>
        </If>
        <If when={draft()}>
          {(value) => (
            <ResourcesLimitsCard
              draft={value()}
              errors={errors()}
              saving={saving()}
              saveError={saveError()}
              limitsMode={profile.view()?.limits_mode ?? null}
              custom={custom()}
              busy={profile.busy()}
              lightLane={profile.view()?.light_lane}
              onLightLane={(enabled) => {
                void profile.chooseLightLane(enabled);
              }}
              onPatch={patch}
              onSave={() => {
                void save();
              }}
              onUseAutomatic={() => {
                void profile.useAutomatic();
              }}
            />
          )}
        </If>
      </SettingsPage>
      <If when={profile.toast() != null}>
        <Toast
          testID="resources-toast"
          text={profile.toast() ?? ""}
          actionLabel="Undo"
          actionTestID="resources-toast-undo"
          onAction={() => {
            void profile.undoProfile();
          }}
          onDismiss={profile.hideToast}
        />
      </If>
    </View>
  );
}

function draftsEqual(a: ResourcesDraft, b: ResourcesDraft): boolean {
  return (
    a.heavyCap === b.heavyCap &&
    a.policy === b.policy &&
    a.warnAt === b.warnAt &&
    a.actAt === b.actAt
  );
}
