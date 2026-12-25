import { Scroll, Text, View } from "nsh";
import type { RuleView } from "../../generated";
import { Button, Chip, EmptyState, Icon, StatusPill } from "../../ui";
import { formatRelativeTime } from "../memory";
import { proposalSourceLine } from "./rules-check-copy";
import { scopeIcon, scopeLabel, senderLabel } from "./rules-copy";
import type { RulesBulk } from "./rules-bulk";
import { RulesBulkBar } from "./rules-bulk-view";
import type { RulesController } from "./rules-controller";
import type { RulesRestore } from "./rules-restore";
import { RulesRetired } from "./rules-retired";

export type RulesProposedProps = {
  readonly controller: RulesController;
  /** Approve all and coordinator triage; the toolbar is hidden without it. */
  readonly bulk?: RulesBulk;
  /** Rejected / retired list with Restore; hidden without it. */
  readonly restore?: RulesRestore;
  readonly onOpenFeed?: () => void;
};

/**
 * Proposed rule cards with Approve, Edit and Reject, then rejected rules with Restore.
 */
export function RulesProposed(props: RulesProposedProps) {
  const controller = props.controller;
  return (
    <View testID="rules-proposed" class="flex-1 min-h-0 px-5 pb-4">
      <If when={controller.proposed().length === 0}>
        <EmptyState
          testID="rules-empty-proposed"
          title="No proposals"
          description="When an agent proposes a rule, it waits here for you."
        />
        <RetiredSection controller={controller} restore={props.restore} />
      </If>
      <If when={controller.proposed().length > 0}>
        <If when={props.bulk}>
          {(bulk) => (
            <RulesBulkBar
              bulk={bulk()}
              count={controller.proposed().length}
              onOpenFeed={props.onOpenFeed}
            />
          )}
        </If>
        <Scroll class="flex-1 min-h-0">
          <View class="gap-2.5">
            <Each
              of={[...controller.proposed()]}
              key={(rule: RuleView) => rule.record_id}
            >
              {(rule) => <ProposedCard controller={controller} rule={rule()} />}
            </Each>
            <RetiredSection controller={controller} restore={props.restore} />
          </View>
        </Scroll>
      </If>
    </View>
  );
}

function RetiredSection(props: {
  readonly controller: RulesController;
  readonly restore?: RulesRestore;
}) {
  return (
    <If when={props.restore}>
      {(restore) => <RulesRetired controller={props.controller} restore={restore()} />}
    </If>
  );
}

function ProposedCard(props: {
  readonly controller: RulesController;
  readonly rule: RuleView;
}) {
  const rule = props.rule;
  return (
    <View
      testID={`rules-proposed-${rule.record_id}`}
      class="gap-2 px-3.5 py-3 rounded-(--radius-panel) border border-s-wait bg-card"
    >
      <View class="flex-row items-center gap-2 flex-wrap">
        <StatusPill kind="waiting" label="Proposed" />
        <Text class="text-[12px] text-muted-foreground">
          {`by ${senderLabel(rule.proposed_by, props.controller.agents())} · ${formatRelativeTime(rule.created_at, props.controller.nowMs())}`}
        </Text>
        <View class="flex-1" />
        <Chip
          label={scopeLabel(rule.scope, props.controller.nodes())}
          icon={scopeIcon(rule.scope)}
        />
        <Each of={rule.tags}>{(tag) => <Chip label={tag()} />}</Each>
      </View>
      <Text
        testID={`rules-proposed-source-${rule.record_id}`}
        class="text-[12px] leading-[16px] text-muted-foreground"
      >
        {proposalSourceLine(rule.source)}
      </Text>
      <Text class="text-[14px] leading-[20px] font-semibold text-foreground">
        {rule.title}
      </Text>
      <If when={rule.reason != null && rule.reason !== ""}>
        <View class="flex-row items-start gap-1.5">
          <Icon name="lightbulb" size={12} color="muted-foreground" decorative />
          <Text class="flex-1 text-[12px] leading-[16px] text-muted-foreground">
            {rule.reason ?? ""}
          </Text>
        </View>
      </If>
      <View class="flex-row items-center gap-2 flex-wrap">
        <Button
          label="Approve"
          size="sm"
          variant="primary"
          testID={`rules-approve-${rule.record_id}`}
          busy={props.controller.busy()}
          onPress={() => void props.controller.approve(rule.record_id)}
        />
        <Button
          label="Edit"
          size="sm"
          icon="pencil"
          testID={`rules-proposed-edit-${rule.record_id}`}
          onPress={() => props.controller.openEdit(rule, "approve")}
        />
        <Button
          label="Reject"
          size="sm"
          variant="dangerOutline"
          testID={`rules-reject-${rule.record_id}`}
          onPress={() => props.controller.askReason("reject", rule.record_id)}
        />
      </View>
    </View>
  );
}
