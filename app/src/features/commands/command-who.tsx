import { Text, View } from "nsh";
import { Button } from "nsh/base";
import type { AgentId, TaskId } from "../../generated";
import { Chip, ProviderLogo, textTooltip } from "../../ui";
import { providerMeta } from "../providers/provider-meta";
import type { RunWho } from "./who";

export type CommandWhoProps = {
  readonly who: RunWho;
  /** Prefix such as the project name, shown first. */
  readonly lead?: string;
  readonly testID?: string;
  readonly onOpenAgent?: (agent: AgentId) => void;
  readonly onOpenTask?: (task: TaskId) => void;
};

/**
 * "project · [logo] agent · task": who started a command and for which task. The agent and the
 * task open when pressed.
 */
export function CommandWho(props: CommandWhoProps) {
  const agentId = () => props.who.agentId;
  const open = () => props.onOpenAgent;
  const provider = () => props.who.provider;
  const name = (
    <Text
      class="font-mono text-[12px] leading-[16px] text-muted-foreground"
      style={{ numberOfLines: 1 }}
    >
      {props.who.agentName}
    </Text>
  );
  return (
    <View
      testID={props.testID}
      class="flex-row items-center gap-1.5 min-w-0 overflow-hidden"
    >
      <If when={props.lead != null}>
        <Text class="text-[12px] text-muted-foreground flex-none">{`${props.lead ?? ""} ·`}</Text>
      </If>
      <If when={provider() != null}>
        <ProviderLogo
          provider={provider() ?? ""}
          size={16}
          displayName={providerMeta(provider() ?? "").displayName}
        />
      </If>
      <If when={agentId() != null && open() != null} else={name}>
        <Button
          testID={props.testID != null ? `${props.testID}-agent` : undefined}
          accessibilityLabel={`Open agent ${props.who.agentName}`}
          onPress={() => {
            const id = agentId();
            if (id != null) {
              open()?.(id);
            }
          }}
          class="rounded-(--radius-sm) hover:bg-surface-2 active:bg-surface-3"
          tooltip={textTooltip("Open this agent")}
        >
          {name}
        </Button>
      </If>
      <If when={props.who.taskTitle != null}>
        <Text class="text-[12px] text-fg-3 flex-none">·</Text>
        <Chip
          label={props.who.taskTitle ?? ""}
          truncate
          testID={props.testID != null ? `${props.testID}-task` : undefined}
          tooltip="Open the task this command was started for"
          onPress={
            props.onOpenTask != null && props.who.taskId != null
              ? () => {
                  const id = props.who.taskId;
                  if (id != null) {
                    props.onOpenTask?.(id);
                  }
                }
              : undefined
          }
        />
      </If>
    </View>
  );
}
