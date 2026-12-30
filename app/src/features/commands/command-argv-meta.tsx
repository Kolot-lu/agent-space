import { Text, View } from "nsh";
import type { CommandRun } from "../../generated";
import { Chip, textTooltip } from "../../ui";
import { repoNameForCwd } from "../repositories";
import { BesideChip } from "./beside-chip";
import { CommandWho } from "./command-who";
import { formatArgv } from "./format";
import { describeRun, tildeHome, type RunContext } from "./who";

export type CommandArgvMetaProps = {
  readonly run: CommandRun;
  readonly maxLines?: number;
  /** Where agents, tasks and projects come from; the section's own props fit. */
  readonly context: RunContext;
};

/**
 * What a command is for (the caller's line, or a short label), the command itself in mono, and
 * "project · agent · task". Used by queued and running rows.
 */
export function CommandArgvMeta(props: CommandArgvMetaProps) {
  const who = () => describeRun(props.run, props.context.agents, props.context.tasks);
  const repo = () => {
    const project = props.context.projects?.find((item) => item.id === props.run.project);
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
      <CommandWho run={props.run} context={props.context} />
    </View>
  );
}
