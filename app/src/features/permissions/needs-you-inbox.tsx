import { Scroll, Text, View } from "nsh";
import type { Agent, PermissionRequest } from "../../generated";
import { Button, EmptyState, Panel } from "../../ui";
import { PermissionBar } from "./permission-bar";
import type { AnswerPermissionFn } from "./types";

export type NeedsYouInboxProps = {
  readonly requests: readonly PermissionRequest[];
  readonly agents: readonly Agent[];
  readonly answeringId?: string | null;
  readonly answerError?: string | null;
  readonly onAnswer?: AnswerPermissionFn;
  readonly onSelectAgent?: (agentId: string) => void;
  readonly testID?: string;
};

/**
 * Project-wide "Needs you" inbox of pending permission requests.
 */
export function NeedsYouInbox(props: NeedsYouInboxProps) {
  const count = () => props.requests.length;
  const agentName = (agentId: string): string =>
    props.agents.find((a) => a.id === agentId)?.name ?? agentId;

  return (
    <View
      testID={props.testID ?? "needs-you-inbox"}
      class="flex-1 min-h-0 flex flex-col gap-2"
    >
      <Text
        testID="needs-you-title"
        class="text-[11px] font-semibold uppercase tracking-wider text-fg-3 flex-none"
      >
        {`Needs you · ${count()}`}
      </Text>
      <If when={count() === 0}>
        <EmptyState
          testID="needs-you-empty"
          title="All clear"
          description="No pending permission requests."
          class="py-4"
        />
      </If>
      <If when={count() > 0}>
        <Scroll
          testID="needs-you-list"
          class="flex-1 min-h-0"
          contentClass="gap-2 pb-2"
        >
          <Each
            of={props.requests}
            key={(r: PermissionRequest) => r.id}
          >
            {(request) => {
              const req = request();
              const forAgent = props.requests.filter(
                (r) => r.agent_id === req.agent_id,
              );
              const position = forAgent.findIndex((r) => r.id === req.id) + 1;
              return (
                <Panel testID={`needs-you-item-${req.id}`} class="p-2 gap-2">
                  <PermissionBar
                    request={req}
                    agentName={agentName(req.agent_id)}
                    position={position}
                    total={forAgent.length}
                    answering={props.answeringId === req.id}
                    error={
                      props.answeringId === req.id ? props.answerError : null
                    }
                    onAnswer={(optionId) => props.onAnswer?.(req, optionId)}
                  />
                  <If when={props.onSelectAgent != null}>
                    <Button
                      label={`Open ${agentName(req.agent_id)}`}
                      size="sm"
                      variant="ghost"
                      testID={`needs-you-open-${req.id}`}
                      onPress={() => props.onSelectAgent?.(req.agent_id)}
                    />
                  </If>
                </Panel>
              );
            }}
          </Each>
        </Scroll>
      </If>
    </View>
  );
}
