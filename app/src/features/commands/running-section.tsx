import { Text, View, cleanup, signal } from "nsh";
import type { Agent, AgentId, CommandRun, Project, Task, TaskId } from "../../generated";
import { Button, Panel, ProgressBar } from "../../ui";
import { ClassChip } from "./class-chip";
import { CommandArgvMeta } from "./command-argv-meta";
import {
  formatArgv,
  formatElapsed,
  formatRssBytes,
  progressPercent,
  shortSuffix,
} from "./format";
import { ProgressSummary } from "./progress-summary";

export type RunningSectionProps = {
  readonly runs: readonly CommandRun[];
  readonly projects?: readonly Project[] | null;
  readonly agents?: readonly Agent[] | null;
  readonly tasks?: readonly Task[] | null;
  readonly onOpenAgent?: (agent: AgentId, project: CommandRun["project"]) => void;
  readonly onOpenTask?: (task: TaskId, project: CommandRun["project"]) => void;
  readonly heavyCap?: number | null;
  /** Short commands running beside the heavy ones: they hold no heavy slot. */
  readonly runningLight?: number;
  readonly onKill: (run: CommandRun) => void;
};

/**
 * Running commands: elapsed (1s tick), progress, peak RAM, Kill.
 */
export function RunningSection(props: RunningSectionProps) {
  const now = signal(Date.now());
  const timer = setInterval(() => now.set(Date.now()), 1000);
  cleanup(() => clearInterval(timer));

  const count = () => props.runs.length;
  const runNote = () => {
    const cap = props.heavyCap;
    if (cap == null) {
      return "Live progress from parsers";
    }
    const light = props.runningLight ?? 0;
    return `${count() - light} of ${cap} heavy slots in use${shortSuffix(light)}`;
  };

  return (
    <View testID="commands-running" class="gap-2" accessibilityLabel="Running">
      <View class="flex-row items-baseline gap-2">
        <Text class="text-[14px] font-semibold text-foreground">Running</Text>
        <View class="rounded-[8px] bg-surface-3 px-1.5 py-px">
          <Text
            testID="commands-running-count"
            class="text-[11px] font-semibold text-fg-2 tabular-nums"
          >
            {() => String(count())}
          </Text>
        </View>
        <Text class="text-[12px] text-fg-3 flex-1">{runNote()}</Text>
      </View>
      <If
        when={count() > 0}
        else={
          <Panel class="px-3.5 py-3.5 border-dashed bg-transparent items-center">
            <Text
              testID="commands-running-empty"
              class="text-[13px] text-muted-foreground text-center"
            >
              Nothing running.
            </Text>
          </Panel>
        }
      >
        <Panel class="overflow-hidden">
          <Each of={props.runs}>
            {(run) => {
              const pct = () => progressPercent(run().progress);
              return (
                <View
                  testID={`commands-running-row-${run().id}`}
                  class="flex-row items-start gap-3 px-3 py-2.5 border-b border-border last:border-b-0"
                >
                  <CommandArgvMeta
                    run={run()}
                    projects={props.projects}
                    agents={props.agents}
                    tasks={props.tasks}
                    onOpenAgent={props.onOpenAgent}
                    onOpenTask={props.onOpenTask}
                    maxLines={2}
                  />
                  <ClassChip cls={run().class} />
                  <Text
                    testID={`commands-elapsed-${run().id}`}
                    class="text-[12px] tabular-nums text-foreground w-[56px] flex-none"
                  >
                    {() => formatElapsed(run().started_at, now())}
                  </Text>
                  <View class="w-[160px] flex-none gap-1">
                    <If when={pct() != null}>
                      <ProgressBar
                        value={pct() ?? 0}
                        thick
                        tone="ok"
                        testID={`commands-progress-${run().id}`}
                      />
                    </If>
                    <ProgressSummary
                      progress={run().progress}
                      testID={`commands-progress-text-${run().id}`}
                    />
                  </View>
                  <Text class="text-[12px] tabular-nums text-foreground w-[52px] flex-none">
                    {() => formatRssBytes(run().peak_rss_bytes)}
                  </Text>
                  <Button
                    label="Kill"
                    size="sm"
                    variant="dangerOutline"
                    icon="kill"
                    testID={`commands-kill-${run().id}`}
                    accessibilityLabel={`Kill ${formatArgv(run().argv)}`}
                    onPress={() => props.onKill(run())}
                  />
                </View>
              );
            }}
          </Each>
        </Panel>
      </If>
    </View>
  );
}
