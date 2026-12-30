import { Text, View } from "nsh";
import type {
  Agent,
  AgentId,
  CommandId,
  CommandRun,
  Project,
  Task,
  TaskId,
} from "../../generated";
import {
  Button,
  Chip,
  ExitPill,
  LoadingIndicator,
  LogView,
  Panel,
  textTooltip,
  type LogLine,
} from "../../ui";
import { repoNameForCwd } from "../repositories";
import {
  exitPill,
  finishedNote,
  formatArgv,
  formatEndedAt,
  formatRunDuration,
} from "./format";
import { BesideChip } from "./beside-chip";
import { agentName, projectName } from "./names";
import { CommandWho } from "./command-who";
import { describeRun, tildeHome } from "./who";

export type FinishedSectionProps = {
  readonly runs: readonly CommandRun[];
  readonly projects?: readonly Project[] | null;
  readonly agents?: readonly Agent[] | null;
  readonly tasks?: readonly Task[] | null;
  readonly onOpenAgent?: (agent: AgentId, project: CommandRun["project"]) => void;
  readonly onOpenTask?: (task: TaskId, project: CommandRun["project"]) => void;
  readonly openId: CommandId | null;
  readonly outputLines: Record<string, string[] | undefined>;
  readonly outputLoading: Record<string, boolean | undefined>;
  readonly onToggleOutput: (id: CommandId) => void;
};

/**
 * Last finished runs with exit pill, duration, notes, and inline output.
 */
export function FinishedSection(props: FinishedSectionProps) {
  const count = () => props.runs.length;
  const resolveAgent = (id: string) => agentName(id, props.agents);

  return (
    <View testID="commands-finished" class="gap-2" accessibilityLabel="Finished">
      <View class="flex-row items-baseline gap-2">
        <Text class="text-[14px] font-semibold text-foreground">Finished</Text>
        <Text class="text-[12px] text-fg-3 flex-1">Last 20</Text>
      </View>
      <If
        when={count() > 0}
        else={
          <Panel class="px-3.5 py-3.5 border-dashed bg-transparent items-center">
            <Text
              testID="commands-finished-empty"
              class="text-[13px] text-muted-foreground text-center"
            >
              No commands yet. Finished runs show here with exit code, duration
              and output.
            </Text>
          </Panel>
        }
      >
        <Panel class="overflow-hidden">
          <Each of={props.runs}>
            {(run) => {
              const who = () => describeRun(run(), props.agents, props.tasks);
              const pill = () => exitPill(run().status);
              const note = () => finishedNote(run().status, resolveAgent);
              const isOpen = () => props.openId === run().id;
              const isKilled = () => run().status.type === "killed";
              const lines = (): LogLine[] =>
                (props.outputLines[run().id] ?? []).map((text, index) => ({
                  id: `${run().id}-${index}`,
                  text,
                }));
              return (
                <View
                  testID={`commands-finished-row-${run().id}`}
                  class="border-b border-border last:border-b-0"
                >
                  <View class="flex-row items-start gap-3 px-3 py-2.5">
                    <View style={{ width: 108, flexShrink: 0 }}>
                      <If when={pill()}>
                        {(view) => (
                          <ExitPill
                            kind={view().kind}
                            label={view().label}
                            testID={`commands-exit-${run().id}`}
                          />
                        )}
                      </If>
                    </View>
                    <View class="flex-1 min-w-0 gap-0.5" style={{ flexShrink: 1 }}>
                      <Text
                        testID={`commands-headline-${run().id}`}
                        class="text-[13px] leading-[18px] font-medium text-foreground"
                        style={{ numberOfLines: 1 }}
                      >
                        {() => who().headline}
                      </Text>
                      <View
                        class="flex-row items-center gap-1.5 min-w-0"
                        tooltip={textTooltip(tildeHome(formatArgv(run().argv)))}
                      >
                        <If
                          when={finishedRepoName(run(), props.projects)}
                        >
                          {(name) => (
                            <Chip
                              label={name()}
                              icon="branch"
                              testID={`commands-finished-repo-${run().id}`}
                            />
                          )}
                        </If>
                        <Text
                          class="font-mono text-[12px] leading-[17px] text-muted-foreground flex-1 min-w-0"
                          style={{ numberOfLines: 2 }}
                        >
                          {() => tildeHome(formatArgv(run().argv))}
                        </Text>
                        <If when={run().light_lane === true}>
                          <BesideChip testID={`commands-beside-${run().id}`} />
                        </If>
                      </View>
                      <Text class="text-[12px] text-fg-3">
                        {() => formatEndedAt(run().finished_at)}
                      </Text>
                    </View>
                    <View style={{ width: 200, flexShrink: 0 }}>
                      <CommandWho
                        testID={`commands-who-${run().id}`}
                        who={who()}
                        lead={projectName(run().project, props.projects)}
                        onOpenAgent={
                          props.onOpenAgent != null
                            ? (agent) => props.onOpenAgent?.(agent, run().project)
                            : undefined
                        }
                        onOpenTask={
                          props.onOpenTask != null
                            ? (task) => props.onOpenTask?.(task, run().project)
                            : undefined
                        }
                      />
                    </View>
                    <View style={{ width: 56, flexShrink: 0 }}>
                      <Text class="text-[12px] tabular-nums text-foreground">
                        {() => formatRunDuration(run())}
                      </Text>
                    </View>
                    <View style={{ width: 200, flexShrink: 0 }}>
                      <If when={note() !== ""}>
                        <Text
                          class={[
                            "text-[12px] leading-[16px]",
                            isKilled() ? "text-s-fail" : "text-fg-2",
                          ].join(" ")}
                          style={{ numberOfLines: 3 }}
                        >
                          {note()}
                        </Text>
                      </If>
                    </View>
                    <View style={{ flexShrink: 0 }}>
                      <Button
                        label="Open output"
                        size="sm"
                        icon="terminal"
                        testID={`commands-output-${run().id}`}
                        accessibilityLabel={`Open output of ${formatArgv(run().argv)}`}
                        onPress={() => props.onToggleOutput(run().id)}
                      />
                    </View>
                  </View>
                  <If when={isOpen()}>
                    <View class="px-3 pb-3">
                      <If
                        when={props.outputLoading[run().id] === true}
                        else={
                          <LogView
                            testID={`commands-log-${run().id}`}
                            lines={lines()}
                            followEnd={false}
                            class="max-h-[220px]"
                          />
                        }
                      >
                        <View class="py-4 items-center">
                          <LoadingIndicator testID={`commands-log-loading-${run().id}`} />
                        </View>
                      </If>
                    </View>
                  </If>
                </View>
              );
            }}
          </Each>
        </Panel>
      </If>
    </View>
  );
}

function finishedRepoName(
  run: CommandRun,
  projects: readonly Project[] | null | undefined,
): string | null {
  const project = projects?.find((item) => item.id === run.project);
  if (project == null) {
    return null;
  }
  return repoNameForCwd(run.cwd, project.repos);
}
