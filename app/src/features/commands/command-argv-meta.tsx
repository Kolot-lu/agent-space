import { Text, View } from "nsh";
import type { Agent, AgentId, CommandRun, Project, Task, TaskId } from "../../generated";
import { Chip, textTooltip } from "../../ui";
import { repoNameForCwd } from "../repositories";
import { BesideChip } from "./beside-chip";
import { CommandWho } from "./command-who";
import { formatArgv } from "./format";
import { projectName } from "./names";
import { describeRun, tildeHome } from "./who";

export type CommandArgvMetaProps = {
  readonly run: CommandRun;
  readonly projects?: readonly Project[] | null;
  readonly agents?: readonly Agent[] | null;
  readonly tasks?: readonly Task[] | null;
  readonly maxLines?: number;
  readonly onOpenAgent?: (agent: AgentId, project: CommandRun["project"]) => void;
  readonly onOpenTask?: (task: TaskId, project: CommandRun["project"]) => void;
};

/**
 * What a command is for (the caller's line, or a short label), the command itself in mono, and
 * "project · agent · task". Used by queued and running rows.
 */
export function CommandArgvMeta(props: CommandArgvMetaProps) {
  const who = () => describeRun(props.run, props.agents, props.tasks);
  const repo = () => {
    const project = props.projects?.find((item) => item.id === props.run.project);
    if (project == null) {
      return null;
    }
    return repoNameForCwd(props.run.cwd, project.repos);
  };
  const command = () => tildeHome(formatArgv(props.run.argv));
  return (
    <View class="flex-1 min-w-0 gap-1">
      <View class="flex-row items-center gap-1.5 min-w-0">
        <Text
          testID={`commands-headline-${props.run.id}`}
          class="text-[13px] leading-[18px] font-medium text-foreground flex-1 min-w-0"
          style={{ numberOfLines: 1 }}
        >
          {() => who().headline}
        </Text>
        <If when={props.run.light_lane === true}>
          <BesideChip testID={`commands-beside-${props.run.id}`} />
        </If>
      </View>
      <View class="flex-row items-center gap-1.5 min-w-0" tooltip={textTooltip(command())}>
        <If when={repo()}>
          {(name) => (
            <Chip
              label={name()}
              icon="branch"
              testID={`commands-repo-${props.run.id}`}
            />
          )}
        </If>
        <Text
          testID={`commands-command-${props.run.id}`}
          class="font-mono text-[12px] leading-[17px] text-muted-foreground flex-1 min-w-0"
          style={
            props.maxLines != null ? { numberOfLines: props.maxLines } : undefined
          }
        >
          {command()}
        </Text>
      </View>
      <CommandWho
        testID={`commands-who-${props.run.id}`}
        who={who()}
        lead={projectName(props.run.project, props.projects)}
        onOpenAgent={
          props.onOpenAgent != null
            ? (agent) => props.onOpenAgent?.(agent, props.run.project)
            : undefined
        }
        onOpenTask={
          props.onOpenTask != null
            ? (task) => props.onOpenTask?.(task, props.run.project)
            : undefined
        }
      />
    </View>
  );
}
