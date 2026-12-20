import { Scroll, Text, View } from "nsh";
import type { RulePairIssue, RuleView } from "../../generated";
import { Button, Chip, EmptyState, Icon, Panel } from "../../ui";
import { formatRelativeTime } from "../memory";
import { scopeIcon, scopeLabel, sourceLabel } from "./rules-copy";
import type { RulesController } from "./rules-controller";
import { EnforcedChip } from "./rules-enforced";

export type RulesConflictsProps = {
  readonly controller: RulesController;
};

/**
 * Duplicate and conflict pairs. Keep A retires B; Keep B retires A.
 */
export function RulesConflicts(props: RulesConflictsProps) {
  const controller = props.controller;
  return (
    <View testID="rules-conflicts" class="flex-1 min-h-0 px-5 pb-4">
      <If when={controller.conflicts().length === 0}>
        <EmptyState
          testID="rules-empty-conflicts"
          title="No conflicts"
          description="Active rules that duplicate or contradict each other show up here."
        />
      </If>
      <If when={controller.conflicts().length > 0}>
        <Scroll class="flex-1 min-h-0">
          <View class="gap-2.5">
            <Each
              of={[...controller.conflicts()]}
              key={(pair: RulePairIssue) =>
                `${pair.a.record_id}:${pair.b.record_id}`
              }
            >
              {(pair) => (
                <ConflictCard controller={controller} pair={pair()} />
              )}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}

function ConflictCard(props: {
  readonly controller: RulesController;
  readonly pair: RulePairIssue;
}) {
  const kind = () =>
    props.pair.kind === "conflict" ? "Conflict" : "Duplicate";
  return (
    <Panel
      testID={`rules-conflict-${props.pair.a.record_id}`}
      class="overflow-hidden"
    >
      <View class="flex-row items-center gap-2 px-3.5 py-2.5 border-b border-border">
        <Icon name="warn" size={14} color="s-fail" decorative />
        <Text class="flex-1 text-[13px] font-semibold text-foreground">
          {kind()}
        </Text>
      </View>
      <View class="flex-row">
        <RuleSide
          label="Rule A"
          rule={props.pair.a}
          controller={props.controller}
          border
        />
        <RuleSide
          label="Rule B"
          rule={props.pair.b}
          controller={props.controller}
        />
      </View>
      <View class="flex-row gap-2 px-3.5 py-2.5 border-t border-border bg-surface-2 flex-wrap">
        <Button
          label="Keep A"
          size="sm"
          testID={`rules-keep-a-${props.pair.a.record_id}`}
          onPress={() => void props.controller.keepPair(props.pair, "a")}
        />
        <Button
          label="Keep B"
          size="sm"
          testID={`rules-keep-b-${props.pair.a.record_id}`}
          onPress={() => void props.controller.keepPair(props.pair, "b")}
        />
        <Button
          label="Edit A"
          size="sm"
          testID={`rules-edit-a-${props.pair.a.record_id}`}
          onPress={() => props.controller.openEdit(props.pair.a, "edit")}
        />
        <Button
          label="Edit B"
          size="sm"
          testID={`rules-edit-b-${props.pair.a.record_id}`}
          onPress={() => props.controller.openEdit(props.pair.b, "edit")}
        />
      </View>
    </Panel>
  );
}

function RuleSide(props: {
  readonly label: string;
  readonly rule: RuleView;
  readonly controller: RulesController;
  readonly border?: boolean;
}) {
  return (
    <View
      class={[
        "flex-1 min-w-0 px-3.5 py-3 gap-2",
        props.border === true ? "border-r border-border" : "",
      ].join(" ")}
    >
      <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        {props.label}
      </Text>
      <Text class="text-[14px] leading-[20px] font-semibold text-foreground">
        {props.rule.title}
      </Text>
      <View class="flex-row gap-1 flex-wrap items-center">
        <Chip
          label={scopeLabel(props.rule.scope, props.controller.nodes())}
          icon={scopeIcon(props.rule.scope)}
          tooltip={scopeLabel(props.rule.scope, props.controller.nodes())}
          truncate
        />
        <Each of={props.rule.tags}>{(tag) => <Chip label={tag()} />}</Each>
        <EnforcedChip checks={props.rule.enforced_by} />
      </View>
      <Text class="text-[12px] text-fg-3">
        {`${sourceLabel(props.rule.source)} · ${formatRelativeTime(props.rule.created_at, props.controller.nowMs())}`}
      </Text>
    </View>
  );
}
