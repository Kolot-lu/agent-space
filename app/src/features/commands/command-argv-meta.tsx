import { Text, View } from "nsh";
import type { Agent, CommandRun, Project } from "../../generated";
import { Chip } from "../../ui";
import { repoNameForCwd } from "../repositories";
import { BesideChip } from "./beside-chip";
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
  const repo = () => {
    const project = props.projects?.find((item) => item.id === props.run.project);
    if (project == null) {
      return null;
    }
    return repoNameForCwd(props.run.cwd, project.repos);
  };
  return (
    <View class="flex-1 min-w-0 gap-1">
      <View class="flex-row items-center gap-1.5 min-w-0">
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
          class="font-mono text-[12px] leading-[17px] text-foreground flex-1 min-w-0"
          style={
            props.maxLines != null ? { numberOfLines: props.maxLines } : undefined
          }
        >
          {formatArgv(props.run.argv)}
        </Text>
        <If when={props.run.light_lane === true}>
          <BesideChip testID={`commands-beside-${props.run.id}`} />
        </If>
      </View>
      <Text class="text-[12px] text-muted-foreground">
        {`${projectName(props.run.project, props.projects)} · ${agentName(props.run.agent, props.agents)}`}
      </Text>
    </View>
  );
}
