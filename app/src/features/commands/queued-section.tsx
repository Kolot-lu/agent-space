import { Text, View } from "nsh";
import type { Agent, AgentId, CommandRun, Project, Task, TaskId } from "../../generated";
import { Button, Icon, Panel } from "../../ui";
import { ClassChip } from "./class-chip";
import { CommandArgvMeta } from "./command-argv-meta";
import { formatArgv, formatQueueReason } from "./format";

export type QueuedSectionProps = {
  readonly runs: readonly CommandRun[];
  readonly projects?: readonly Project[] | null;
  readonly agents?: readonly Agent[] | null;
  readonly tasks?: readonly Task[] | null;
  readonly onOpenAgent?: (agent: AgentId, project: CommandRun["project"]) => void;
  readonly onOpenTask?: (task: TaskId, project: CommandRun["project"]) => void;
  readonly onRunNext: (id: string) => void;
  readonly onCancel: (id: string) => void;
  readonly runningLight?: number;
};

/**
 * Queued commands table: position, argv, why it waits, Run next / Cancel.
 */
export function QueuedSection(props: QueuedSectionProps) {
  const count = () => props.runs.length;
  return (
    <View testID="commands-queued" class="gap-2" accessibilityLabel="Queued">
      <View class="flex-row items-baseline gap-2">
        <Text class="text-[14px] font-semibold text-foreground">Queued</Text>
        <View class="rounded-[8px] bg-surface-3 px-1.5 py-px">
          <Text
            testID="commands-queued-count"
            class="text-[11px] font-semibold text-fg-2 tabular-nums"
          >
            {() => String(count())}
          </Text>
        </View>
        <Text class="text-[12px] text-fg-3 flex-1">
          Runs top to bottom as slots free up
        </Text>
      </View>
      <If
        when={count() > 0}
        else={
          <Panel class="px-3.5 py-3.5 border-dashed bg-transparent items-center">
            <Text
              testID="commands-queued-empty"
              class="text-[13px] text-muted-foreground text-center"
            >
              Nothing waiting. When the device is busy, heavy commands from
              agents line up here.
            </Text>
          </Panel>
        }
      >
        <Panel class="overflow-hidden">
          <Each of={props.runs}>
            {(run) => {
              const queued = () => {
                const status = run().status;
                return status.type === "queued" ? status : null;
              };
              const position = () => queued()?.position ?? 0;
              const why = () => {
                const status = queued();
                return status != null ? formatQueueReason(status.reason, props.runningLight) : "";
              };
              const whyIsRam = () => queued()?.reason.type === "memory";
              return (
                <View
                  testID={`commands-queued-row-${run().id}`}
                  class="flex-row items-start gap-3 px-3 py-2.5 border-b border-border last:border-b-0"
                >
                  <View
                    class="w-[22px] h-[22px] rounded-full bg-surface-3 items-center justify-center flex-none"
                    accessibilityLabel={`Position ${position()}`}
                  >
                    <Text class="text-[12px] font-semibold tabular-nums">
                      {() => String(position())}
                    </Text>
                  </View>
                  <CommandArgvMeta
                    run={run()}
                    projects={props.projects}
                    agents={props.agents}
                    tasks={props.tasks}
                    onOpenAgent={props.onOpenAgent}
                    onOpenTask={props.onOpenTask}
                  />
                  <ClassChip cls={run().class} />
                  <View class="flex-row items-center gap-1 min-w-[120px]">
                    <Icon
                      name={whyIsRam() ? "ram" : "hourglass"}
                      size={12}
                      color={whyIsRam() ? "s-wait" : "fg-2"}
                      decorative
                    />
                    <Text
                      class={[
                        "text-[12px]",
                        whyIsRam() ? "text-s-wait" : "text-fg-2",
                      ].join(" ")}
                    >
                      {why()}
                    </Text>
                  </View>
                  <View class="flex-row gap-1.5 flex-none">
                    <Button
                      label="Run next"
                      size="sm"
                      testID={`commands-run-next-${run().id}`}
                      accessibilityLabel={`Run ${formatArgv(run().argv)} next`}
                      onPress={() => props.onRunNext(run().id)}
                    />
                    <Button
                      label="Cancel"
                      size="sm"
                      variant="ghost"
                      testID={`commands-cancel-${run().id}`}
                      accessibilityLabel={`Cancel ${formatArgv(run().argv)}`}
                      onPress={() => props.onCancel(run().id)}
                    />
                  </View>
                </View>
              );
            }}
          </Each>
        </Panel>
      </If>
    </View>
  );
}
