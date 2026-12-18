import type { Agent } from "../../generated";
import { Button } from "../../ui";
import { agentActionFlags } from "./agent-actions";

export type AgentDetailActionsProps = {
  readonly agent: Agent;
  readonly busy?: boolean;
  readonly onPause?: (agent: Agent) => void | Promise<void>;
  readonly onResume?: (agent: Agent) => void | Promise<void>;
  readonly onStop?: (agent: Agent) => void | Promise<void>;
  readonly runAction: (
    action: ((agent: Agent) => void | Promise<void>) | undefined,
    agent: Agent,
  ) => Promise<void>;
};

/**
 * Pause / Resume / Stop controls for the agent detail header.
 */
export function AgentDetailActions(props: AgentDetailActionsProps) {
  const flags = () => agentActionFlags(props.agent.status);
  const busy = () => props.busy === true;
  return (
    <>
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
    </>
  );
}
