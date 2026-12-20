import { Scroll, Text, View } from "nsh";
import { Button, Chip, EmptyState, Icon } from "../../ui";
import { formatRelativeTime } from "../memory";
import {
  enforcedLabel,
  lastUsedValue,
  scopeIcon,
  scopeLabel,
  sourceLabel,
} from "./rules-copy";
import type { RulesController } from "./rules-controller";
import { RulesHistory } from "./rules-history";

export type RulesInspectorProps = {
  readonly controller: RulesController;
};

/**
 * Right-hand rule detail: text, scope, source, checks, history, Edit / Retire.
 */
export function RulesInspector(props: RulesInspectorProps) {
  const controller = props.controller;
  const inspect = () => controller.inspect();
  return (
    <View
      testID="rules-inspector"
      accessibilityLabel="Rule inspector"
      class="w-[340px] flex-none flex-col min-h-0 border-l border-border bg-surface px-4 py-4"
    >
      <If when={inspect() == null && controller.inspectError() == null}>
        <EmptyState
          testID="rules-inspector-empty"
          title="Select a rule"
          description="Its text, source and history appear here."
        />
      </If>
      <If when={controller.inspectError() != null}>
        <Text testID="rules-inspect-error" class="text-[13px] text-destructive">
          {controller.inspectError() ?? ""}
        </Text>
      </If>
      <If when={inspect()}>
        {(loaded) => (
          <InspectBody controller={controller} inspect={loaded()} />
        )}
      </If>
    </View>
  );
}

function InspectBody(props: {
  readonly controller: RulesController;
  readonly inspect: NonNullable<ReturnType<RulesController["inspect"]>>;
}) {
  const inspect = () => props.inspect;
  const rule = () => inspect().rule;
  const advice = () => rule().enforced_by.length === 0;
  return (
    <Scroll class="flex-1 min-h-0">
      <View class="gap-3.5">
        <View class="flex-row items-center gap-1.5">
          <Chip label="Active" />
          <View class="flex-1" />
          <Button
            label="Edit"
            size="sm"
            icon="pencil"
            testID="rules-edit"
            onPress={() => props.controller.openEdit(rule(), "edit")}
          />
          <Button
            label="Retire"
            size="sm"
            icon="trash"
            variant="dangerOutline"
            testID="rules-retire"
            onPress={() =>
              props.controller.askReason("retire", rule().record_id)
            }
          />
        </View>
        <Text
          testID="rules-inspector-title"
          class="text-[15px] leading-[20px] font-semibold text-foreground"
        >
          {rule().title}
        </Text>
        <If when={rule().body !== ""}>
          <Text
            testID="rules-inspector-body"
            class="text-[13px] leading-[18px] text-foreground"
          >
            {rule().body}
          </Text>
        </If>
        <View class="flex-row gap-1 flex-wrap">
          <Chip
            label={scopeLabel(rule().scope, props.controller.nodes())}
            icon={scopeIcon(rule().scope)}
          />
          <Each of={rule().tags}>{(tag) => <Chip label={tag()} />}</Each>
        </View>
        <Field label="Source" value={sourceLabel(rule().source)} />
        <Field
          label="Since"
          value={formatRelativeTime(rule().created_at, props.controller.nowMs())}
        />
        <Field
          label="Last used"
          value={lastUsedValue(rule().last_matched_at, props.controller.nowMs())}
        />
        <Text class="text-[11px] leading-[14px] font-semibold text-fg-3 uppercase">
          Enforced by
        </Text>
        <If
          when={!advice()}
          else={
            <Text
              testID="rules-advice-only"
              class="text-[12px] leading-[16px] text-muted-foreground"
            >
              Advice only. Agents get it in their context, nothing checks it.
            </Text>
          }
        >
          <Text class="text-[12px] leading-[16px] text-foreground">
            {enforcedLabel(rule().enforced_by)}
          </Text>
        </If>
        <Text class="text-[11px] leading-[14px] font-semibold text-fg-3 uppercase">
          History
        </Text>
        <RulesHistory
          history={inspect().history}
          nowMs={props.controller.nowMs()}
        />
      </View>
    </Scroll>
  );
}

function Field(props: { readonly label: string; readonly value: string }) {
  return (
    <View class="flex-row gap-3">
      <Text class="w-[72px] flex-none text-[12px] leading-[16px] text-fg-3">
        {props.label}
      </Text>
      <Text class="flex-1 min-w-0 text-[12px] leading-[16px] text-foreground">
        {props.value}
      </Text>
    </View>
  );
}
