import { Text, View } from "nsh";
import type { BuildOutput } from "../../generated";
import { Button, Panel, ProgressBar, TextInput } from "../../ui";
import { budgetGbText } from "./build-budget";
import type { StorageController } from "./controller";
import { formatRelativeTime, formatStorageSize } from "./format";

export type BuildOutputCardProps = {
  readonly output: BuildOutput;
  readonly controller: StorageController;
};

/** Build output of agent worktrees against the device budget, and the budget input. */
export function BuildOutputCard(props: BuildOutputCardProps) {
  const output = () => props.output;
  const over = () => output().device_bytes - output().budget_bytes;
  const usage = () =>
    `${formatStorageSize(output().device_bytes)} of ${formatStorageSize(output().budget_bytes)}` +
    (output().budget_is_default ? " (default budget)" : "");
  const freed = () => {
    const last = output().last_freed;
    return last == null
      ? null
      : `Last freed ${formatStorageSize(last.freed_bytes)}, ${formatRelativeTime(last.at, props.controller.nowMs())}`;
  };
  return (
    <Panel testID="storage-build-output" class="px-4 py-3.5 gap-2.5">
      <View class="flex-row items-baseline gap-2 flex-wrap">
        <Text class="flex-1 text-[13px] font-semibold text-foreground">Build output</Text>
        <Text testID="storage-build-usage" class="text-[13px] text-foreground tabular-nums">
          {usage()}
        </Text>
      </View>
      <ProgressBar
        testID="storage-build-meter"
        thick
        tone={over() > 0 ? "warn" : "default"}
        value={(output().device_bytes / Math.max(1, output().budget_bytes)) * 100}
        accessibilityLabel={`Build output on this device: ${usage()}`}
      />
      <If when={over() > 0}>
        <Text testID="storage-build-over" class="text-[12px] text-s-wait">
          {`Over budget by ${formatStorageSize(over())}`}
        </Text>
      </If>
      <Text testID="storage-build-project" class="text-[12px] text-muted-foreground">
        {`This project: ${formatStorageSize(output().bytes)}`}
      </Text>
      <If when={freed() != null}>
        <Text testID="storage-build-freed" class="text-[12px] text-muted-foreground">
          {freed() ?? ""}
        </Text>
      </If>
      <BudgetInput output={output()} controller={props.controller} />
    </Panel>
  );
}

function BudgetInput(props: BuildOutputCardProps) {
  const controller = props.controller;
  const shown = () => controller.budgetDraft() ?? budgetGbText(props.output.budget_bytes);
  const save = () => {
    void controller.saveBudget(shown());
  };
  return (
    <View class="gap-1.5 pt-2 border-t border-border">
      <View class="flex-row items-center gap-2 flex-wrap">
        <Text class="text-[13px] text-foreground">Budget, GB</Text>
        <TextInput
          value={shown()}
          onChange={controller.setBudgetDraft}
          onSubmit={save}
          accessibilityLabel="Build output budget in GB"
          testID="storage-budget-input"
          class="w-[96px]"
        />
        <Button
          label="Save"
          size="sm"
          testID="storage-budget-save"
          disabled={controller.busy()}
          onPress={save}
        />
        <If when={!props.output.budget_is_default}>
          <Button
            label="Use default"
            size="sm"
            variant="ghost"
            testID="storage-budget-default"
            disabled={controller.busy()}
            onPress={() => {
              void controller.useDefaultBudget();
            }}
          />
        </If>
      </View>
      <Text class="text-[12px] text-fg-3">
        The budget is for the whole device; only build output of agents that are not working is
        removed.
      </Text>
      <If when={controller.budgetError() != null}>
        <Text testID="storage-budget-error" class="text-[12px] text-destructive">
          {controller.budgetError() ?? ""}
        </Text>
      </If>
    </View>
  );
}
