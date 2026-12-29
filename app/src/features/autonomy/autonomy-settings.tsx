import type { JSX } from "nsh";
import { Scroll, Text, View, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { AutonomyMode, Project } from "../../generated";
import type { ProjectAutonomyStore } from "./autonomy-controller";
import {
  Button,
  Checkbox,
  Panel,
  RadioCard,
  RadioCardGroup,
  TextInput,
} from "../../ui";
import { bindProjectAutonomy } from "./autonomy-bind";
import { AutonomyStoppedBanner } from "./autonomy-banner";
import { ReviewerCard } from "../reviewer/reviewer-card";
import {
  AUTONOMY_MODES,
  autonomyModeDescription,
  autonomyModeLabel,
  PAUSE_AUTONOMY_NOTE,
  runningStatusText,
} from "./autonomy-copy";
import {
  draftFromPolicy,
  draftsEqual,
  policyFromDraft,
  validateAutonomyDraft,
  type AutonomyDraft,
} from "./autonomy-validation";
export type AutonomySettingsProps = {
  readonly client: DaemonClient;
  readonly project: Project;
};

/**
 * Project settings → Autonomy: mode cards, stop conditions, run status.
 */
export function AutonomySettings(props: AutonomySettingsProps) {
  const storeOf = bindProjectAutonomy({
    client: () => props.client,
    projectId: () => props.project.id,
  });
  const draft = signal<AutonomyDraft | null>(null);
  const saved = signal<AutonomyDraft | null>(null);
  const saving = signal(false);
  const saveError = signal<string | null>(null);
  const saveOk = signal(false);

  const current = (): AutonomyDraft | null => {
    const local = draft();
    if (local != null) {
      return local;
    }
    const policy = storeOf()?.snapshot()?.policy;
    return policy == null ? null : draftFromPolicy(policy);
  };

  function patch(partial: Partial<AutonomyDraft>): void {
    const base = current();
    if (base == null) {
      return;
    }
    draft.set({ ...base, ...partial });
    saveOk.set(false);
  }

  const dirty = (): boolean => {
    const now = current();
    const baseline = saved() ?? (storeOf()?.snapshot()?.policy != null
      ? draftFromPolicy(storeOf()!.snapshot()!.policy)
      : null);
    return now != null && baseline != null && !draftsEqual(now, baseline);
  };

  async function save(): Promise<void> {
    const now = current();
    const store = storeOf();
    if (now == null || store == null) {
      return;
    }
    const policy = policyFromDraft(now);
    if (policy == null) {
      return;
    }
    saving.set(true);
    saveError.set(null);
    saveOk.set(false);
    await store.setPolicy(props.client, policy);
    saving.set(false);
    const err = store.error();
    if (err != null) {
      saveError.set(err);
      return;
    }
    const next = store.snapshot()?.policy;
    if (next != null) {
      const nextDraft = draftFromPolicy(next);
      draft.set(nextDraft);
      saved.set(nextDraft);
    }
    saveOk.set(true);
  }

  const errors = () => {
    const now = current();
    return now == null
      ? { tokens: null, minutes: null, failures: null }
      : validateAutonomyDraft(now);
  };

  return (
    <Scroll testID="autonomy-settings" class="flex-1" contentClass="p-6 gap-4">
      <View class="gap-1">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          Autonomy
        </Text>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          How far the coordinator goes without you. Also switchable in the top bar.
        </Text>
      </View>
      <If when={storeOf()?.error() != null && current() == null}>
        <Text testID="autonomy-settings-load-error" class="text-[13px] text-destructive">
          {storeOf()?.error()}
        </Text>
      </If>
      <If when={current() != null}>
        <RadioCardGroup
          testID="autonomy-mode-cards"
          accessibilityLabel="Autonomy mode"
        >
          <Each of={AUTONOMY_MODES} key={(mode) => mode}>
            {(mode) => (
              <RadioCard
                testID={`autonomy-mode-${mode()}`}
                label={autonomyModeLabel(mode())}
                description={autonomyModeDescription(mode())}
                checked={current()?.mode === mode()}
                disabled={saving()}
                onSelect={() => patch({ mode: mode() as AutonomyMode })}
              />
            )}
          </Each>
        </RadioCardGroup>
        <Panel testID="autonomy-stop-panel" class="px-4 py-1">
          <Text class="text-[13px] font-semibold text-foreground pt-3 pb-1">
            Stop conditions
          </Text>
          <StopRow
            testID="autonomy-tokens"
            label="Token budget"
            checked={current()?.tokensOn === true}
            disabled={saving()}
            onChange={(tokensOn) => patch({ tokensOn })}
          >
            <TextInput
              testID="autonomy-tokens-input"
              accessibilityLabel="Token budget"
              value={current()?.tokensText ?? ""}
              disabled={saving() || current()?.tokensOn !== true}
              class="w-20 text-right"
              onChange={(tokensText) => patch({ tokensText })}
            />
          </StopRow>
          <If when={errors().tokens != null}>
            <Text testID="autonomy-tokens-error" class="text-[12px] text-destructive pb-2">
              {errors().tokens}
            </Text>
          </If>
          <StopRow
            testID="autonomy-minutes"
            label="Time budget"
            checked={current()?.minutesOn === true}
            disabled={saving()}
            onChange={(minutesOn) => patch({ minutesOn })}
          >
            <TextInput
              testID="autonomy-minutes-input"
              accessibilityLabel="Time budget in minutes"
              value={current()?.minutesText ?? ""}
              disabled={saving() || current()?.minutesOn !== true}
              class="w-20 text-right"
              onChange={(minutesText) => patch({ minutesText })}
            />
            <Text class="text-[12px] text-fg-3">min</Text>
          </StopRow>
          <If when={errors().minutes != null}>
            <Text testID="autonomy-minutes-error" class="text-[12px] text-destructive pb-2">
              {errors().minutes}
            </Text>
          </If>
          <StopRow
            testID="autonomy-failures"
            label="Pause after repeated failures"
            checked={current()?.failuresOn === true}
            disabled={saving()}
            last
            onChange={(failuresOn) => patch({ failuresOn })}
          >
            <TextInput
              testID="autonomy-failures-input"
              accessibilityLabel="Failure limit"
              value={current()?.failuresText ?? ""}
              disabled={saving() || current()?.failuresOn !== true}
              class="w-14 text-right"
              onChange={(failuresText) => patch({ failuresText })}
            />
          </StopRow>
          <If when={errors().failures != null}>
            <Text testID="autonomy-failures-error" class="text-[12px] text-destructive pb-2">
              {errors().failures}
            </Text>
          </If>
        </Panel>
        <View class="flex-row items-center gap-2">
          <Button
            label="Save"
            variant="primary"
            testID="autonomy-save"
            busy={saving()}
            disabled={
              saving() ||
              !dirty() ||
              errors().tokens != null ||
              errors().minutes != null ||
              errors().failures != null
            }
            onPress={() => void save()}
          />
          <If when={saveError() != null}>
            <Text testID="autonomy-save-error" class="text-[12px] text-destructive">
              {saveError()}
            </Text>
          </If>
          <If when={saveOk() && saveError() == null}>
            <Text testID="autonomy-save-ok" class="text-[12px] text-muted-foreground">
              Saved
            </Text>
          </If>
        </View>
        <AutonomyStatus store={storeOf()} client={props.client} />
      </If>
      <ReviewerCard client={props.client} project={props.project} />
    </Scroll>
  );
}

function StopRow(props: {
  readonly testID: string;
  readonly label: string;
  readonly checked: boolean;
  readonly disabled?: boolean;
  readonly last?: boolean;
  readonly onChange: (checked: boolean) => void;
  readonly children?: JSX.Element;
}) {
  return (
    <View
      testID={props.testID}
      class={[
        "flex-row items-center gap-3 py-2.5",
        props.last === true ? "" : "border-b border-border",
      ].join(" ")}
    >
      <Checkbox
        testID={`${props.testID}-on`}
        checked={props.checked}
        disabled={props.disabled}
        accessibilityLabel={props.label}
        onChange={props.onChange}
      >
        <Text class="flex-1 text-[13px] text-foreground">{props.label}</Text>
      </Checkbox>
      <View class="flex-row items-center gap-1.5">{props.children}</View>
    </View>
  );
}

function AutonomyStatus(props: {
  readonly store: ProjectAutonomyStore | null;
  readonly client: DaemonClient;
}) {
  const snap = () => props.store?.snapshot() ?? null;
  const running = () => snap()?.state.kind === "running";
  return (
    <View testID="autonomy-status" class="gap-2">
      <If when={running() && snap() != null}>
        <View class="gap-1">
          <View class="flex-row items-center gap-3">
            <Text class="text-[13px] text-muted-foreground">
              {runningStatusText(snap()!.tokensUsed, snap()!.minutesUsed)}
            </Text>
            <Button
              testID="autonomy-pause"
              label="Pause"
              size="sm"
              disabled={props.store?.acting() === true}
              onPress={() => {
                void props.store?.pause(props.client);
              }}
            />
          </View>
          <Text class="text-[12px] text-fg-3">{PAUSE_AUTONOMY_NOTE}</Text>
        </View>
      </If>
      <AutonomyStoppedBanner
        state={snap()?.state ?? null}
        acting={props.store?.acting() === true}
        onResume={() => {
          void props.store?.resume(props.client);
        }}
      />
    </View>
  );
}
