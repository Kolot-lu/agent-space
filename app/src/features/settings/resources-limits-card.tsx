import type { JSX } from "nsh";
import { Text, View } from "nsh";
import type { MemoryPolicy } from "../../generated";
import {
  Button,
  Chip,
  Icon,
  Panel,
  SegmentedControl,
  Stepper,
  Switch,
  TextInput,
} from "../../ui";
import { FieldError } from "./field-error";
import {
  customFieldsHint,
  type CustomLimitFields,
} from "./resources-copy";
import {
  resourcesDraftValid,
  type ResourcesDraft,
  type ResourcesFieldErrors,
} from "./resources-validation";

const POLICY_OPTIONS: readonly {
  readonly value: MemoryPolicy;
  readonly label: string;
}[] = [
  { value: "warn", label: "Warn" },
  { value: "ask", label: "Ask" },
  { value: "auto", label: "Auto-kill" },
];

export type ResourcesLimitsCardProps = {
  readonly draft: ResourcesDraft;
  readonly errors: ResourcesFieldErrors;
  readonly saving: boolean;
  readonly saveError: string | null;
  readonly limitsMode: "auto" | "manual" | null;
  readonly custom: CustomLimitFields;
  readonly busy: boolean;
  readonly onPatch: (partial: Partial<ResourcesDraft>) => void;
  readonly onSave: () => void;
  readonly onUseAutomatic: () => void;
  /** Absent for a daemon without the lane: the switch is hidden. */
  readonly lightLane?: boolean;
  readonly onLightLane: (enabled: boolean) => void;
  /** Why the last change of the switch or the profile failed. */
  readonly actionError?: string | null;
};

/**
 * Command limits card with Automatic / Manual mode and optional custom chips.
 */
export function ResourcesLimitsCard(props: ResourcesLimitsCardProps) {
  return (
    <Panel testID="resources-panel" class="px-4 py-1">
      <If when={props.limitsMode != null}>
        <View
          testID="resources-limits-mode"
          class="flex-row items-center gap-2.5 py-2.5 border-b border-border flex-wrap"
        >
          <Icon name="sliders" size={12} color="fg-2" decorative />
          <If when={props.limitsMode === "auto"}>
            <View class="flex-1 flex-row items-center gap-1 flex-wrap">
              <Text class="text-[13px] font-semibold text-foreground">
                Limits: Automatic
              </Text>
              <Text class="text-[13px] text-muted-foreground">(from profile)</Text>
            </View>
            <Text class="text-[12px] text-fg-3">
              Edit any field to set it yourself.
            </Text>
          </If>
          <If when={props.limitsMode === "manual"}>
            <View class="flex-1 flex-row items-center gap-1 flex-wrap">
              <Text class="text-[13px] font-semibold text-foreground">
                Limits: Manual
              </Text>
              <Text class="text-[13px] text-foreground">·</Text>
              <Button
                label="Use automatic"
                variant="link"
                size="sm"
                testID="resources-use-automatic"
                class="h-5 px-0.5"
                disabled={props.busy || props.saving}
                onPress={props.onUseAutomatic}
              />
            </View>
            <If when={customFieldsHint(props.custom.count) !== ""}>
              <Text
                testID="resources-custom-hint"
                class="text-[12px] text-fg-3"
              >
                {customFieldsHint(props.custom.count)}
              </Text>
            </If>
          </If>
        </View>
      </If>
      <ResourceRow
        title="Max heavy commands at once"
        help="Extra ones wait in a queue, oldest first."
        testID="resources-heavy"
        custom={props.custom.heavy}
      >
        <Stepper
          value={props.draft.heavyCap}
          min={1}
          max={8}
          disabled={props.saving}
          testID="resources-heavy-stepper"
          accessibilityLabel="Max heavy commands at once"
          onChange={(heavyCap) => props.onPatch({ heavyCap })}
        />
      </ResourceRow>
      <If when={props.lightLane !== undefined}>
        <ResourceRow
          title="Let short checks run beside a heavy command"
          help="A command counts as short after 3 successful runs, none over 3 minutes or a sixth of the memory; it starts only when the CPU is calm and memory is left."
          testID="resources-light-lane"
        >
          <Switch
            checked={props.lightLane === true}
            disabled={props.busy}
            testID="resources-light-lane-switch"
            accessibilityLabel="Let short checks run beside a heavy command"
            onChange={props.onLightLane}
          />
        </ResourceRow>
      </If>
      <ResourceRow
        title="Memory policy"
        help="What happens at the “act” threshold. Observed commands are never killed."
        testID="resources-policy"
        wrap
        custom={props.custom.policy}
      >
        <SegmentedControl
          options={POLICY_OPTIONS}
          value={props.draft.policy}
          disabled={props.saving}
          testID="resources-policy-seg"
          accessibilityLabel="Memory policy"
          onChange={(policy) => props.onPatch({ policy })}
        />
      </ResourceRow>
      <ResourceRow
        title="Warn at"
        help="Shows a banner and queues new heavy commands."
        testID="resources-warn"
        custom={props.custom.warn}
      >
        <PercentField
          value={props.draft.warnAt}
          testID="resources-warn-input"
          accessibilityLabel="Warn threshold percent"
          disabled={props.saving}
          onChange={(warnAt) => props.onPatch({ warnAt })}
        />
      </ResourceRow>
      <If when={props.errors.warnAt != null}>
        <FieldError testID="resources-warn-error" message={props.errors.warnAt} />
      </If>
      <ResourceRow
        title="Act at"
        help="Asks you which heavy commands to kill."
        testID="resources-act"
        last
        custom={props.custom.act}
      >
        <PercentField
          value={props.draft.actAt}
          testID="resources-act-input"
          accessibilityLabel="Act threshold percent"
          disabled={props.saving}
          onChange={(actAt) => props.onPatch({ actAt })}
        />
      </ResourceRow>
      <If when={props.errors.actAt != null}>
        <FieldError testID="resources-act-error" message={props.errors.actAt} />
      </If>
      <View class="flex-row items-center gap-2 py-3">
        <Button
          label="Save"
          variant="primary"
          testID="resources-save"
          disabled={props.saving || !resourcesDraftValid(props.draft)}
          busy={props.saving}
          onPress={props.onSave}
        />
        <If when={props.saveError != null}>
          <Text testID="resources-save-error" class="text-[12px] text-destructive">
            {props.saveError ?? ""}
          </Text>
        </If>
      </View>
    </Panel>
  );
}

/** One titled settings row of the Resources cards. */
export function ResourceRow(props: {
  readonly title: string;
  readonly help: string;
  readonly testID: string;
  readonly children?: JSX.Element;
  readonly wrap?: boolean;
  readonly last?: boolean;
  readonly custom?: boolean;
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
          props.wrap === true ? "flex-1 min-w-[240px] gap-0.5" : "flex-1 gap-0.5"
        }
      >
        <View class="flex-row items-center gap-1.5">
          <Text class="text-[13px] font-medium text-foreground">{props.title}</Text>
          <If when={props.custom === true}>
            <Chip
              label="custom"
              testID={`${props.testID}-custom`}
            />
          </If>
        </View>
        <Text class="text-[12px] leading-[16px] text-fg-3">{props.help}</Text>
      </View>
      {props.children}
    </View>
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
