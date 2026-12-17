import { Text, View } from "nsh";
import type { Agent, CommandRun, Project } from "../../generated";
import { formatArgv } from "./format";
import { agentName, projectName } from "./names";

export type CommandArgvMetaProps = {
  readonly run: CommandRun;
  readonly projects?: readonly Project[] | null;
  readonly agents?: readonly Agent[] | null;
  readonly maxLines?: number;
};

/**
 * Argv (mono) + "project · agent" used by queued and running rows.
 */
export function CommandArgvMeta(props: CommandArgvMetaProps) {
  return (
    <View class="flex-1 min-w-0 gap-1">
      <Text
        class="font-mono text-[12px] leading-[17px] text-foreground"
        style={
          props.maxLines != null ? { numberOfLines: props.maxLines } : undefined
        }
      >
        {formatArgv(props.run.argv)}
      </Text>
      <Text class="text-[12px] text-muted-foreground">
        {`${projectName(props.run.project, props.projects)} · ${agentName(props.run.agent, props.agents)}`}
      </Text>
    </View>
  );
}
