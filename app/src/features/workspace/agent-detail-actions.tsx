import type { Agent } from "../../generated";
import { Button } from "../../ui";
import { agentActionFlags, canRemoveAgent, type AgentSessionAction } from "./agent-actions";
import type { AgentActionHandlers, AgentRunAction } from "./agent-actions-props";

export type AgentDetailActionsProps = {
  readonly agent: Agent;
  readonly busy?: boolean;
  readonly runAction: AgentRunAction;
  /** Start now / Wake now / Sleep now, when the agent offers one. */
  readonly session?: AgentSessionAction | null;
} & AgentActionHandlers;

/**
 * Session button plus Pause / Resume / Stop controls for the agent detail header.
 */
export function AgentDetailActions(props: AgentDetailActionsProps) {
  const flags = () => agentActionFlags(props.agent.status);
  const busy = () => props.busy === true;
  return (
    <>
      <If when={props.onSession != null ? props.session : null}>
        {(session) => (
          <Button
            icon={session().icon}
            label={session().label}
            size="sm"
            testID="workspace-session-action"
            disabled={busy()}
            onPress={() =>
              void props.runAction(
                (agent) => props.onSession?.(agent, session().command),
                props.agent,
              )
            }
          />
        )}
      </If>
      <Button
        icon="pause"
        label="Pause"
        size="sm"
        testID="workspace-pause"
        disabled={!flags().canPause || busy()}
        busy={busy() && flags().canPause}
        onPress={() => void props.runAction(props.onPause, props.agent)}
      />
      <Button
        icon="activity"
        label="Resume"
        size="sm"
        testID="workspace-resume"
        disabled={!flags().canResume || busy()}
        busy={busy() && flags().canResume}
        onPress={() => void props.runAction(props.onResume, props.agent)}
      />
      <Button
        icon="square"
        label="Stop"
        size="sm"
        variant="dangerOutline"
        testID="workspace-stop"
        disabled={!flags().canStop || busy()}
        busy={busy() && flags().canStop}
        onPress={() => void props.runAction(props.onStop, props.agent)}
      />
      <If when={props.onRemove != null && canRemoveAgent(props.agent)}>
        <Button
          icon="trash"
          label="Remove"
          size="sm"
          variant="dangerOutline"
          testID="workspace-remove"
          disabled={busy()}
          onPress={() => props.onRemove?.(props.agent)}
        />
      </If>
    </>
  );
}
