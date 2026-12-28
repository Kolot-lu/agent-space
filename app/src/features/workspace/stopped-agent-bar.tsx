import { Text, View } from "nsh";
import type { Agent } from "../../generated";
import { Button } from "../../ui";
import { isTerminalAgentStatus } from "./agent-actions";

export type StoppedAgentBarProps = {
  /** An agent with a `paused`, `stopped` or `failed` status. */
  readonly agent: Agent;
  /** A written message waits for the answer to "Start and send?". */
  readonly asking: boolean;
  readonly disabled: boolean;
  readonly onStart?: () => void;
  readonly onStartAndSend?: () => void;
  readonly onCancel?: () => void;
};

/** An agent with such a status does not work until the user brings it back. */
export function showsStoppedBar(agent: Agent): boolean {
  return agent.status.type === "paused" || isTerminalAgentStatus(agent.status);
}

/** What the message field says while its agent is paused; other states keep their own. */
export const PAUSED_PLACEHOLDER = "Message to continue";

/** Above the message field: why the agent is not working, and how to bring it back. */
export function StoppedAgentBar(props: StoppedAgentBarProps) {
  const text = (): string => {
    if (props.asking) {
      return `Start ${props.agent.name} and send?`;
    }
    const status = props.agent.status;
    if (status.type === "paused") {
      return `${props.agent.name} is paused. Write a message to continue.`;
    }
    return status.type === "failed"
      ? `${props.agent.name} failed: ${status.reason}`
      : `${props.agent.name} is stopped.`;
  };
  return (
    <View testID="workspace-stopped" class="flex-row items-center gap-2">
      <Text testID="workspace-stopped-text" class="flex-1 min-w-0 text-[13px] text-muted-foreground">
        {text()}
      </Text>
      <If
        when={props.asking}
        else={
          <If when={props.onStart != null}>
            <Button
              testID={props.agent.status.type === "paused" ? "workspace-continue" : "workspace-start-again"}
              label={props.agent.status.type === "paused" ? "Continue" : "Start again"}
              size="sm"
              disabled={props.disabled}
              onPress={() => props.onStart?.()}
            />
          </If>
        }
      >
        <Button
          testID="workspace-start-cancel"
          label="Cancel"
          variant="ghost"
          size="sm"
          onPress={() => props.onCancel?.()}
        />
        <Button
          testID="workspace-start-send"
          label="Start and send"
          variant="primary"
          size="sm"
          disabled={props.disabled}
          onPress={() => props.onStartAndSend?.()}
        />
      </If>
    </View>
  );
}
