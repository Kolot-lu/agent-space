import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { Button, Checkbox, Icon, Panel } from "../../ui";
import type { CommandRun } from "../../generated";
import {
  classLabel,
  formatArgv,
  formatRssBytes,
} from "../commands/format";
import { agentName, projectName } from "../commands/names";
import {
  ASK_FOOTER_LINK,
  askFooterPrefix,
  askTitleText,
  killableMetaLine,
} from "./format";
import type { MemoryGuardController } from "./controller";

export type MemoryAskDialogProps = {
  readonly controller: MemoryGuardController;
};

/**
 * Ask-policy dialog to pick heavy commands to kill (design Agents memory95).
 */
export function MemoryAskDialog(props: MemoryAskDialogProps) {
  const controller = props.controller;
  const view = () => controller.view();
  const isBusy = () => controller.busy();
  const selectedCount = () => controller.selectedCount();

  return (
    <Dialog
      open={controller.dialogOpen()}
      animation="fade"
      role="dialog"
      accessibilityLabel="Memory almost full"
      closeOnEscape={!isBusy()}
      closeOnBackdropPress={!isBusy()}
      onOpenChange={({ open: next }) => {
        if (!next) {
          controller.closeDialog();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[600px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="memory-ask-dialog" class="gap-0">
        <View class="flex-row gap-3 px-[18px] pt-4 pb-2.5">
          <Icon name="warn" size={16} color="s-fail" class="mt-0.5" decorative />
          <View class="flex-1 min-w-0 gap-1">
            <Text
              testID="memory-ask-title"
              class="text-[15px] leading-[20px] font-semibold text-foreground"
            >
              {() => askTitleText(view().ram)}
            </Text>
            <Text class="text-[13px] leading-[18px] text-muted-foreground">
              Agent Space will kill the selected commands. Their agents are told
              the command was killed and can run it again later.
            </Text>
          </View>
        </View>

        <View class="px-[18px] pb-3.5 gap-2">
          <Panel testID="memory-ask-list" class="overflow-hidden p-0">
            <Each of={controller.killable()}>
              {(run) => (
                <KillableRow
                  run={run()}
                  checked={controller.selected().has(run().id)}
                  project={projectName(run().project, controller.projects())}
                  agent={agentName(run().agent, controller.agents())}
                  disabled={isBusy()}
                  onCheckedChange={(checked) => {
                    const id = run().id;
                    if (checked !== controller.selected().has(id)) {
                      controller.toggleSelected(id);
                    }
                  }}
                />
              )}
            </Each>
            <If when={controller.killable().length === 0}>
              <Text
                testID="memory-ask-empty"
                class="px-3 py-2.5 text-[13px] text-muted-foreground"
              >
                No killable commands are running.
              </Text>
            </If>
          </Panel>
          <View class="flex-row flex-wrap items-center gap-1">
            <Text
              testID="memory-ask-footer"
              class="text-[12px] leading-[16px] text-fg-3"
            >
              {() => askFooterPrefix(view())}
            </Text>
            <Button
              label={ASK_FOOTER_LINK}
              size="sm"
              variant="ghost"
              testID="memory-ask-settings-link"
              onPress={controller.openResources}
              class="h-auto px-0 py-0"
            />
          </View>
          <If when={controller.killFailures().length > 0}>
            <Text
              testID="memory-ask-failures"
              class="text-[12px] leading-[16px] text-destructive"
            >
              {() => controller.killFailures().join(" · ")}
            </Text>
          </If>
          <If when={controller.error() != null && controller.error() !== ""}>
            <Text
              testID="memory-ask-error"
              class="text-[12px] leading-[16px] text-destructive"
            >
              {() => controller.error() ?? ""}
            </Text>
          </If>
        </View>

        <View class="flex-row items-center justify-end gap-2 px-[18px] py-3 border-t border-border">
          <Button
            label="Not now"
            testID="memory-ask-snooze"
            onPress={controller.snooze}
            disabled={isBusy()}
          />
          <Button
            label={
              selectedCount() === 0
                ? "Kill selected (0)"
                : `Kill selected (${selectedCount()})`
            }
            variant="danger"
            icon="kill"
            testID="memory-ask-kill"
            onPress={() => {
              void controller.killSelected();
            }}
            disabled={isBusy() || selectedCount() === 0}
            busy={isBusy()}
          />
        </View>
      </View>
    </Dialog>
  );
}

function KillableRow(props: {
  readonly run: CommandRun;
  readonly checked: boolean;
  readonly project: string;
  readonly agent: string;
  readonly disabled: boolean;
  readonly onCheckedChange: (checked: boolean) => void;
}) {
  const meta = () =>
    killableMetaLine({
      project: props.project,
      agent: props.agent,
      classLabel: classLabel(props.run.class),
    });
  return (
    <Checkbox
      checked={props.checked}
      disabled={props.disabled}
      testID={`memory-ask-row-${props.run.id}`}
      accessibilityLabel={formatArgv(props.run.argv)}
      onChange={props.onCheckedChange}
      class="px-3 py-2.5 border-b border-border w-full"
    >
      <Text
        testID={`memory-ask-cmd-${props.run.id}`}
        class="flex-1 min-w-0 text-[13px] font-medium font-mono text-foreground truncate"
      >
        {formatArgv(props.run.argv)}
      </Text>
      <Text class="text-[12px] text-fg-3 flex-none">{meta()}</Text>
      <Text
        testID={`memory-ask-rss-${props.run.id}`}
        class="w-16 text-right text-[13px] font-semibold tabular-nums text-foreground flex-none"
      >
        {formatRssBytes(props.run.peak_rss_bytes)}
      </Text>
    </Checkbox>
  );
}
