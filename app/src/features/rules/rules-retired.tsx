import { Text, View } from "nsh";
import type { RuleView } from "../../generated";
import { Button, Chip } from "../../ui";
import { formatRelativeTime } from "../memory";
import { scopeIcon, scopeLabel } from "./rules-copy";
import type { RulesController } from "./rules-controller";
import { RETIRED_VISIBLE, retiredNewestFirst, type RulesRestore } from "./rules-restore";

export type RulesRetiredProps = {
  readonly controller: RulesController;
  readonly restore: RulesRestore;
};

/**
 * Collapsible list of rejected and retired rules under the proposals, each with Restore.
 */
export function RulesRetired(props: RulesRetiredProps) {
  const restore = props.restore;
  const rules = () => retiredNewestFirst(props.controller.retired());
  const shown = () => (restore.showAll() ? rules() : rules().slice(0, RETIRED_VISIBLE));
  return (
    <If when={rules().length > 0}>
      <View testID="rules-retired" class="gap-2 pt-3">
        <Button
          label={`Rejected and retired (${rules().length})`}
          icon={restore.open() ? "chev-down" : "chev-right"}
          size="sm"
          variant="ghost"
          testID="rules-retired-toggle"
          onPress={restore.toggle}
        />
        <If when={restore.open()}>
          <View class="gap-2">
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              Restore puts a rule back into the proposals, where you can approve it.
            </Text>
            <If when={restore.error()}>
              {(text) => (
                <Text testID="rules-retired-error" class="text-[13px] text-destructive">
                  {text()}
                </Text>
              )}
            </If>
            <Each of={shown()} key={(rule: RuleView) => rule.record_id}>
              {(rule) => <RetiredRow controller={props.controller} restore={restore} rule={rule()} />}
            </Each>
            <If when={!restore.showAll() && rules().length > RETIRED_VISIBLE}>
              <Button
                label={`Show all ${rules().length}`}
                size="sm"
                variant="ghost"
                testID="rules-retired-show-all"
                onPress={restore.showEverything}
              />
            </If>
          </View>
        </If>
      </View>
    </If>
  );
}

function RetiredRow(props: {
  readonly controller: RulesController;
  readonly restore: RulesRestore;
  readonly rule: RuleView;
}) {
  const rule = props.rule;
  return (
    <View
      testID={`rules-retired-${rule.record_id}`}
      class="flex-row items-center gap-3 px-3.5 py-2.5 rounded-(--radius-panel) border border-border bg-card"
    >
      <View class="flex-1 min-w-0 gap-0.5">
        <Text class="text-[13px] leading-[18px] text-foreground" style={{ numberOfLines: 2 }}>
          {rule.title}
        </Text>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {`Retired ${formatRelativeTime(rule.updated_at, props.controller.nowMs())}`}
        </Text>
      </View>
      <Chip label={scopeLabel(rule.scope, props.controller.nodes())} icon={scopeIcon(rule.scope)} />
      <Button
        label="Restore"
        icon="refresh"
        size="sm"
        testID={`rules-restore-${rule.record_id}`}
        busy={props.restore.restoring() === rule.record_id}
        disabled={props.restore.restoring() != null}
        onPress={() => void props.restore.restore(rule.record_id)}
      />
    </View>
  );
}
