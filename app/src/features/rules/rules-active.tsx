import { List, Text, View } from "nsh";
import { Button } from "nsh/base";
import type { RuleView } from "../../generated";
import { Chip, EmptyState, Panel } from "../../ui";
import {
  deliveredLabel,
  scopeIcon,
  scopeLabel,
  updatedLabel,
  type PlanNodeName,
} from "./rules-copy";
import type { RulesController } from "./rules-controller";
import { EnforcedChip } from "./rules-enforced";

export type RulesActiveProps = {
  readonly controller: RulesController;
};

/**
 * Active rules table: Rule · Scope · Tags · Enforced by · Delivered to · Updated.
 */
export function RulesActive(props: RulesActiveProps) {
  const controller = props.controller;
  const rows = () => controller.visibleActive();
  return (
    <View testID="rules-active" class="flex-1 min-h-0 px-5 pb-4">
      <If when={rows().length === 0}>
        <EmptyState
          testID="rules-empty-active"
          title="No active rules"
          description="Add a rule, or approve one the coordinator proposed."
        />
      </If>
      <If when={rows().length > 0}>
        <Panel class="flex-1 min-h-0 overflow-hidden">
          <HeaderRow />
          <List
            each={[...rows()]}
            keyExtractor={(rule: RuleView) => rule.record_id}
            estimatedItemSize={44}
            testID="rules-active-list"
            class="flex-1"
            accessibilityLabel="Active rules"
          >
            {(rule) => (
              <ActiveRow
                rule={rule()}
                selected={controller.selectedId() === rule().record_id}
                nodes={controller.nodes()}
                nowMs={controller.nowMs()}
                onPress={() => controller.select(rule().record_id)}
              />
            )}
          </List>
        </Panel>
      </If>
    </View>
  );
}

function HeaderRow() {
  return (
    <View class="flex-row items-center gap-2 px-2.5 py-1.5 border-b border-border bg-surface-2">
      <Text class="flex-[1.7] min-w-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Rule
      </Text>
      <Text class="flex-[1.6] min-w-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Scope
      </Text>
      <Text class="flex-[0.8] min-w-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Tags
      </Text>
      <Text class="flex-[1.2] min-w-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Enforced by
      </Text>
      <Text class="flex-1 min-w-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Delivered to
      </Text>
      <Text class="w-[72px] shrink-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Updated
      </Text>
    </View>
  );
}

function ActiveRow(props: {
  readonly rule: RuleView;
  readonly selected: boolean;
  readonly nodes: readonly PlanNodeName[];
  readonly nowMs: number;
  readonly onPress: () => void;
}) {
  return (
    <Button
      testID={`rules-row-${props.rule.record_id}`}
      accessibilityLabel={props.rule.title}
      selected={props.selected}
      onPress={props.onPress}
      class={[
        "flex-row items-center gap-2 px-2.5 min-h-[44px] border-b border-border overflow-hidden",
        props.selected ? "bg-accent-soft" : "hover:bg-surface-2",
      ].join(" ")}
    >
      <Text class="flex-[1.7] min-w-0 text-[13px] leading-[17px] text-foreground">
        {props.rule.title}
      </Text>
      <View class="flex-[1.6] min-w-0 overflow-hidden">
        <Chip
          label={scopeLabel(props.rule.scope, props.nodes)}
          icon={scopeIcon(props.rule.scope)}
          tooltip={scopeLabel(props.rule.scope, props.nodes)}
          truncate
        />
      </View>
      <View class="flex-[0.8] min-w-0 flex-row gap-1 flex-wrap overflow-hidden">
        <Each of={props.rule.tags}>
          {(tag) => <Chip label={tag()} />}
        </Each>
      </View>
      <View class="flex-[1.2] min-w-0 overflow-hidden">
        <EnforcedChip checks={props.rule.enforced_by} />
      </View>
      <Text class="flex-1 min-w-0 text-[12px] text-muted-foreground">
        {deliveredLabel(props.rule.last_matched_at, props.nowMs)}
      </Text>
      <Text class="w-[72px] shrink-0 text-[12px] text-fg-3 tabular-nums">
        {updatedLabel(props.rule.updated_at, props.nowMs)}
      </Text>
    </Button>
  );
}
