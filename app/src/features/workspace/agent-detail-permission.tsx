import type { Agent, PermissionRequest } from "../../generated";
import {
  PermissionBar,
  pendingForAgent,
  type AnswerPermissionFn,
} from "../permissions";

export type AgentDetailPermissionProps = {
  readonly agent: Agent;
  readonly pending: readonly PermissionRequest[];
  readonly answeringId?: string | null;
  readonly answerError?: string | null;
  readonly onAnswer?: AnswerPermissionFn;
};

/**
 * First pending permission for this agent, if any.
 */
export function AgentDetailPermission(props: AgentDetailPermissionProps) {
  const forAgent = () => pendingForAgent(props.pending, props.agent.id);
  const first = () => forAgent()[0];
  return (
    <If when={first()}>
      {(request) => (
        <PermissionBar
          request={request()}
          agentName={props.agent.name}
          position={1}
          total={forAgent().length}
          answering={props.answeringId === request().id}
          error={
            props.answeringId === request().id ? props.answerError : null
          }
          onAnswer={(optionId) => props.onAnswer?.(request(), optionId)}
        />
      )}
    </If>
  );
}
