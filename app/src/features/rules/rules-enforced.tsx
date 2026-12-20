import { Text, View } from "nsh";
import type { RuleCheck, RuleView } from "../../generated";
import { Button, Chip, Icon, Panel } from "../../ui";
import {
  canEditChecks,
  checkKindIcon,
  checkKindLabel,
  checkReferenceDisplay,
} from "./rules-check-copy";
import { enforcedLabel } from "./rules-copy";
import type { RulesController } from "./rules-controller";

export type EnforcedChipProps = {
  readonly checks: readonly RuleCheck[];
};

/** Check name with a check icon, or Advice with a bulb. */
export function EnforcedChip(props: EnforcedChipProps) {
  const advice = props.checks.length === 0;
  return (
    <Chip
      label={enforcedLabel(props.checks)}
      icon={advice ? "lightbulb" : "check-circle"}
      truncate
    />
  );
}

export type RulesEnforcedSectionProps = {
  readonly controller: RulesController;
  readonly rule: RuleView;
};

/**
 * Inspector “Enforced by”: one row per check, or advice with Turn into a check.
 */
export function RulesEnforcedSection(props: RulesEnforcedSectionProps) {
  const rule = () => props.rule;
  const advice = () => rule().enforced_by.length === 0;
  const editable = () => canEditChecks(rule().status);
  return (
    <View class="gap-2">
      <Text class="text-[11px] leading-[14px] font-semibold text-fg-3 uppercase">
        Enforced by
      </Text>
      <If
        when={!advice()}
        else={
          <View class="gap-2">
            <Text
              testID="rules-advice-only"
              class="text-[12px] leading-[16px] text-muted-foreground"
            >
              Advice only — nothing checks this rule
            </Text>
            <If when={editable()}>
              <Button
                label="Turn into a check"
                size="sm"
                icon="wrench"
                testID="rules-turn-into-check"
                onPress={() => props.controller.openChecks(rule())}
              />
            </If>
          </View>
        }
      >
        <Panel testID="rules-enforced-list" class="px-2.5 py-2 gap-2">
          <Each of={[...rule().enforced_by]}>
            {(check, index) => (
              <EnforcedRow check={check()} index={index()} />
            )}
          </Each>
        </Panel>
        <If when={editable()}>
          <Button
            label="Edit checks"
            size="sm"
            icon="pencil"
            testID="rules-edit-checks"
            onPress={() => props.controller.openChecks(rule())}
          />
        </If>
      </If>
    </View>
  );
}

function EnforcedRow(props: {
  readonly check: RuleCheck;
  readonly index: number;
}) {
  return (
    <View testID={`rules-enforced-row-${props.index}`} class="gap-0.5">
      <View class="flex-row items-center gap-1.5">
        <Icon
          name={checkKindIcon(props.check.kind)}
          size={12}
          color="muted-foreground"
          decorative
        />
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {checkKindLabel(props.check.kind)}
        </Text>
      </View>
      <Text class="text-[12px] leading-[16px] font-mono text-foreground">
        {checkReferenceDisplay(props.check)}
      </Text>
    </View>
  );
}
