import { Text, View } from "nsh";
import { Button, Chip, SegmentedControl } from "../../ui";
import {
  SCOPE_KINDS,
  countersLine,
  uniqueTags,
  type ScopeKind,
} from "./rules-copy";
import type { RulesController, RulesTab } from "./rules-controller";

export type RulesHeaderProps = {
  readonly controller: RulesController;
};

/**
 * Title, explainer, counters, Add rule, filters and status tabs.
 */
export function RulesHeader(props: RulesHeaderProps) {
  const controller = props.controller;
  const tags = () => uniqueTags(controller.active());
  const tabOptions = () => {
    const counts = controller.counts();
    return [
      { value: "active" as const, label: `Active ${counts.active}` },
      { value: "proposed" as const, label: `Proposed ${counts.proposed}` },
      { value: "conflicts" as const, label: `Conflicts ${counts.conflicts}` },
      { value: "stale" as const, label: `Stale ${counts.stale}` },
    ];
  };
  return (
    <View class="px-5 pt-[18px] pb-3 gap-3 flex-none">
      <View class="flex-row items-start gap-2.5 flex-wrap">
        <View class="flex-1 min-w-[240px] gap-0.5">
          <Text
            testID="rules-title"
            class="text-[20px] leading-[26px] font-semibold text-foreground"
          >
            Rules
          </Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            Agreements the coordinator and you collected while working. Each
            task gets the rules that match its scope.
          </Text>
        </View>
        <Button
          label="Import…"
          icon="file"
          testID="rules-import-open"
          onPress={() => void controller.openImport()}
        />
        <Button
          label="Export…"
          testID="rules-export-open"
          onPress={() => void controller.openExport()}
        />
        <Button
          label="Add rule"
          icon="plus"
          variant="primary"
          testID="rules-add"
          onPress={() => controller.openAdd()}
        />
      </View>
      <Text
        testID="rules-counters"
        class="text-[12px] leading-[16px] text-muted-foreground"
      >
        {countersLine(controller.counts())}
      </Text>
      <If when={controller.tab() === "active" && !controller.catalogEmpty()}>
        <View
          class="flex-row items-center gap-1.5 flex-wrap"
          accessibilityLabel="Filters"
        >
          <Text class="text-[12px] text-fg-3 mr-0.5">Scope</Text>
          <Each of={[...SCOPE_KINDS]}>
            {(item) => (
              <Chip
                label={item().label}
                testID={`rules-scope-${item().id}`}
                selected={controller.scopeKind() === item().id}
                onPress={() => controller.setScopeKind(item().id as ScopeKind)}
              />
            )}
          </Each>
          <View class="w-px h-4 bg-border mx-1.5" />
          <Text class="text-[12px] text-fg-3 mr-0.5">Tags</Text>
          <Each of={tags()}>
            {(item) => (
              <Chip
                label={item()}
                testID={`rules-tag-${item()}`}
                selected={controller.tag() === item()}
                onPress={() => controller.setTag(item())}
              />
            )}
          </Each>
        </View>
      </If>
      <SegmentedControl
        testID="rules-tabs"
        accessibilityLabel="Rule status"
        value={controller.tab()}
        options={tabOptions()}
        onChange={(value) => controller.setTab(value as RulesTab)}
      />
    </View>
  );
}
