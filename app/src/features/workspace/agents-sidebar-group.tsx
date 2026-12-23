import { Scroll, View, keymap } from "nsh";
import type { Agent, AgentId, ProviderInfo } from "../../generated";
import {
  AgentCommandLine,
  agentCommandHintFor,
  type CommandsStore,
} from "../commands";
import { AgentNavItem, EmptyState, LoadingIndicator, displayNameOf } from "../../ui";
import { limitResumeHint, mapAgentStatus } from "./agent-status";
import type { WorkspaceSelection } from "./workspace-selection";

export type AgentsGroupBodyProps = {
  readonly agents: readonly Agent[] | null;
  readonly loading?: boolean;
  readonly selection: WorkspaceSelection;
  readonly unreadByAgent?: () => Map<AgentId, number>;
  readonly ordered: readonly Agent[];
  readonly providers?: readonly ProviderInfo[];
  readonly commandsStore?: CommandsStore;
  /** 1-based slot-queue position of an agent, from the sessions store. */
  readonly queuePosition?: (agent: AgentId) => number | null;
  readonly onSelectCommands?: () => void;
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
          const status = mapAgentStatus(
            agent().status,
            props.queuePosition?.(agent().id) ?? null,
          );
          const n = index() + 1;
          const commandHint = () => {
            const runs = props.commandsStore?.runs() ?? null;
            if (runs == null) {
              return null;
            }
            return agentCommandHintFor(runs, agent().id, {
              includeReason: false,
            });
          };
          return (
            <View class="gap-0.5 min-w-0">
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
                  props.selection.type === "agent" &&
                  props.selection.id === agent().id
                }
                onPress={() => props.onSelect?.(agent())}
              />
              <If when={commandHint()}>
                {(hint) => (
                  <AgentCommandLine
                    testID={`workspace-agent-waiting-${agent().id}`}
                    hint={hint()}
                    onPress={props.onSelectCommands}
                    class="pl-6 pr-2 py-0.5 w-full"
                  />
                )}
              </If>
            </View>
          );
        }}
      </Each>
    </Scroll>
  );
}
