import { Text, View } from "nsh";
import { Button } from "nsh/base";
import type { CommandRun } from "../../generated";
import { Chip, ProviderLogo, textTooltip } from "../../ui";
import { providerMeta } from "../providers/provider-meta";
import { projectName } from "./names";
import { describeRun, type RunContext } from "./who";

export type CommandWhoProps = {
  readonly run: CommandRun;
  /** Where agents, tasks and projects come from, and what opening them does. */
  readonly context: RunContext;
};

/**
 * "project · [logo] agent · task": who started a command and for which task. The agent and the
 * task open when pressed.
 */
export function CommandWho(props: CommandWhoProps) {
  const testID = `commands-who-${props.run.id}`;
  const project = props.run.project;
  const who = () => describeRun(props.run, props.context.agents, props.context.tasks);
  const agentId = () => who().agentId;
  const open = () => props.context.onOpenAgent;
  const provider = () => who().provider;
  const name = (
    <Text
      class="font-mono text-[12px] leading-[16px] text-muted-foreground"
      style={{ numberOfLines: 1 }}
    >
      {() => who().agentName}
    </Text>
  );
  return (
    <View
      testID={testID}
      class="flex-row items-center gap-1.5 min-w-0 overflow-hidden"
    >
      <Text class="text-[12px] text-muted-foreground flex-none">
        {`${projectName(project, props.context.projects)} ·`}
      </Text>
      <If when={provider() != null}>
        <ProviderLogo
          provider={provider() ?? ""}
          size={16}
          displayName={providerMeta(provider() ?? "").displayName}
        />
      </If>
      <If when={agentId() != null && open() != null} else={name}>
        <Button
          testID={`${testID}-agent`}
          accessibilityLabel={`Open agent ${() => who().agentName}`}
          onPress={() => {
            const id = agentId();
            if (id != null) {
              open()?.(id, project);
            }
          }}
          class="rounded-(--radius-sm) hover:bg-surface-2 active:bg-surface-3"
          tooltip={textTooltip("Open this agent")}
        >
          {name}
        </Button>
      </If>
      <If when={who().taskTitle != null}>
        <Text class="text-[12px] text-fg-3 flex-none">·</Text>
        <Chip
          label={who().taskTitle ?? ""}
          truncate
          testID={`${testID}-task`}
          tooltip="Open the task this command was started for"
          onPress={
            props.context.onOpenTask != null && who().taskId != null
              ? () => {
                  const id = who().taskId;
                  if (id != null) {
                    props.context.onOpenTask?.(id, project);
                  }
                }
              : undefined
          }
        />
      </If>
    </View>
  );
}
