import type { JSX } from "nsh";
import { Text, View, effect, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { MemoryPolicy, Project } from "../../generated";
import { ResourcesStorageSummary } from "../storage";
import {
  Button,
  Panel,
  SegmentedControl,
  Stepper,
  TextInput,
} from "../../ui";
import type { CommandsStore } from "../commands";
import { FieldError } from "./field-error";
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
};

const POLICY_OPTIONS: readonly {
  readonly value: MemoryPolicy;
  readonly label: string;
}[] = [
  { value: "warn", label: "Warn" },
  { value: "ask", label: "Ask" },
  { value: "auto", label: "Auto-kill" },
];

/**
 * Settings › Resources: heavy cap, memory policy, warn/act thresholds.
 */
export function ResourcesSettings(props: ResourcesSettingsProps) {
  const store = props.store;
  const draft = signal<ResourcesDraft | null>(null);
  const baseline = signal<ResourcesDraft | null>(null);
  const saving = signal(false);
  const saveError = signal<string | null>(null);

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
    if (current == null || !draftsEqual(current, next)) {
      draft.set(next);
    }
    if (base == null || !draftsEqual(base, next)) {
      baseline.set(next);
    }
  });

  const errors = () => {
    const value = draft();
    return value != null
      ? validateResourcesDraft(value)
      : { warnAt: null, actAt: null };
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
    }
    saving.set(false);
  }

  return (
    <SettingsPage
      testID="resources-settings"
      title="Resources"
      titleTestID="resources-title"
      subtitle="Keep agents from freezing this machine. Heavy = Test, E2E and Build commands."
    >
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
          <Panel testID="resources-panel" class="px-4 py-1">
            <ResourceRow
              title="Max heavy commands at once"
              help="Extra ones wait in a queue, oldest first."
              testID="resources-heavy"
            >
              <Stepper
                value={value().heavyCap}
                min={1}
                max={8}
                disabled={saving()}
                testID="resources-heavy-stepper"
                accessibilityLabel="Max heavy commands at once"
                onChange={(heavyCap) => patch({ heavyCap })}
              />
            </ResourceRow>
            <ResourceRow
              title="Memory policy"
              help="What happens at the “act” threshold. Observed commands are never killed."
              testID="resources-policy"
              wrap
            >
              <SegmentedControl
                options={POLICY_OPTIONS}
                value={value().policy}
                disabled={saving()}
                testID="resources-policy-seg"
                accessibilityLabel="Memory policy"
                onChange={(policy) => patch({ policy })}
              />
            </ResourceRow>
            <ResourceRow
              title="Warn at"
              help="Shows a banner and queues new heavy commands."
              testID="resources-warn"
            >
              <PercentField
                value={value().warnAt}
                testID="resources-warn-input"
                accessibilityLabel="Warn threshold percent"
                disabled={saving()}
                onChange={(warnAt) => patch({ warnAt })}
              />
            </ResourceRow>
            <If when={errors().warnAt != null}>
              <FieldError
                testID="resources-warn-error"
                message={errors().warnAt}
              />
            </If>
            <ResourceRow
              title="Act at"
              help="Asks you which heavy commands to kill."
              testID="resources-act"
              last
            >
              <PercentField
                value={value().actAt}
                testID="resources-act-input"
                accessibilityLabel="Act threshold percent"
                disabled={saving()}
                onChange={(actAt) => patch({ actAt })}
              />
            </ResourceRow>
            <If when={errors().actAt != null}>
              <FieldError
                testID="resources-act-error"
                message={errors().actAt}
              />
            </If>
            <View class="flex-row items-center gap-2 py-3">
              <Button
                label="Save"
                variant="primary"
                testID="resources-save"
                disabled={saving() || !resourcesDraftValid(value())}
                busy={saving()}
                onPress={() => {
                  void save();
                }}
              />
              <If when={saveError() != null}>
                <Text
                  testID="resources-save-error"
                  class="text-[12px] text-destructive"
                >
                  {() => saveError() ?? ""}
                </Text>
              </If>
            </View>
          </Panel>
        )}
      </If>
    </SettingsPage>
  );
}

function ResourceRow(props: {
  readonly title: string;
  readonly help: string;
  readonly testID: string;
  readonly children?: JSX.Element;
  readonly wrap?: boolean;
  readonly last?: boolean;
}) {
  return (
    <View
      testID={props.testID}
      class={[
        "flex-row items-center gap-4 py-3",
        props.wrap === true ? "flex-wrap" : "",
        props.last === true ? "" : "border-b border-border",
      ].join(" ")}
    >
      <View
        class={
          props.wrap === true
            ? "flex-1 min-w-[240px] gap-0.5"
            : "flex-1 gap-0.5"
        }
      >
        <Text class="text-[13px] font-medium text-foreground">
          {props.title}
        </Text>
        <Text class="text-[12px] leading-[16px] text-fg-3">{props.help}</Text>
      </View>
      {props.children}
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

function PercentField(props: {
  readonly value: number;
  readonly testID: string;
  readonly accessibilityLabel: string;
  readonly disabled?: boolean;
  readonly onChange: (value: number) => void;
}) {
  return (
    <View class="flex-row items-center gap-1.5">
      <TextInput
        value={String(props.value)}
        testID={props.testID}
        accessibilityLabel={props.accessibilityLabel}
        disabled={props.disabled}
        class="w-14 text-right"
        onChange={(text) => {
          const parsed = Number.parseInt(text.replace(/[^\d-]/g, ""), 10);
          if (Number.isFinite(parsed)) {
            props.onChange(parsed);
          }
        }}
      />
      <Text class="text-[12px] text-fg-3">% RAM</Text>
    </View>
  );
}
