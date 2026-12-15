import { Scroll, View, keymap } from "nsh";
import type { Agent, AgentId, ProviderInfo } from "../../generated";
import { AgentNavItem, EmptyState, LoadingIndicator, displayNameOf } from "../../ui";
import { limitResumeHint, mapAgentStatus } from "./agent-status";

export type AgentsGroupBodyProps = {
  readonly agents: readonly Agent[] | null;
  readonly loading?: boolean;
  readonly selection:
    | { readonly type: "feed" }
    | { readonly type: "tasks" }
    | { readonly type: "messages" }
    | { readonly type: "settings" }
    | { readonly type: "agent"; readonly id: AgentId };
  readonly unreadByAgent?: () => Map<AgentId, number>;
  readonly ordered: readonly Agent[];
  readonly providers?: readonly ProviderInfo[];
  readonly onSelect?: (agent: Agent) => void;
};

/**
 * Agents list body: loading, empty, or scrollable nav rows.
 */
export function AgentsGroupBody(props: AgentsGroupBodyProps) {
  return (
    <View class="flex-1 min-h-0 flex flex-col">
      <If when={props.agents == null && props.loading === true}>
        <View testID="workspace-agents-loading" class="px-3 py-6">
          <LoadingIndicator label="Loading agents" />
        </View>
      </If>
      <If
        when={
          props.agents != null &&
          props.agents.length === 0 &&
          props.loading !== true
        }
      >
        <EmptyState
          testID="workspace-agents-empty"
          title="No agents yet"
          description="Send a message in Feed to start the coordinator."
          class="py-6"
        />
      </If>
      <If when={props.agents != null && props.agents.length > 0}>
        <AgentListScroll {...props} />
      </If>
    </View>
  );
}

function AgentListScroll(props: AgentsGroupBodyProps) {
  return (
    <Scroll
      testID="workspace-agent-list"
      class="flex-1 min-h-0"
      contentClass="px-1.5 pb-3 gap-0.5"
    >
      <Each of={props.ordered} key={(a: Agent) => a.id}>
        {(agent, index) => {
          const status = mapAgentStatus(agent().status);
          const n = index() + 1;
          return (
            <AgentNavItem
              testID={`workspace-agent-${agent().id}`}
              name={agent().name}
              statusLabel={status.label}
              dotClass={status.dotClass}
              unreadCount={props.unreadByAgent?.()?.get(agent().id) ?? 0}
              limitHint={limitResumeHint(agent().status)}
              shortcutHint={n <= 9 ? keymap.label(`mod+${n}`) : null}
              providerId={agent().model.provider}
              providerDisplayName={displayNameOf(
                agent().model.provider,
                props.providers ?? [],
              )}
              selected={
                props.selection.type === "agent" && props.selection.id === agent().id
              }
              onPress={() => props.onSelect?.(agent())}
            />
          );
        }}
      </Each>
    </Scroll>
  );
}
