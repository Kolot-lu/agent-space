import { Text, View, keymap } from "nsh";
import type { Agent, AgentId, ProviderInfo } from "../../generated";
import {
  AgentCommandLine,
  agentCommandHintFor,
  type CommandsStore,
} from "../commands";
import { AgentNavItem, EmptyState, LoadingIndicator, displayNameOf } from "../../ui";
import { limitResumeHint, mapAgentStatus, type AgentFacts } from "./agent-status";
import type { WorkspaceSelection } from "./workspace-selection";

export type AgentsGroupBodyProps = {
  readonly agents: readonly Agent[] | null;
  readonly loading?: boolean;
  /** The device is not connected, so agents that were not read yet cannot be. */
  readonly notConnected?: boolean;
  readonly selection: WorkspaceSelection;
  readonly unreadByAgent?: () => Map<AgentId, number>;
  readonly ordered: readonly Agent[];
  readonly providers?: readonly ProviderInfo[];
  readonly commandsStore?: CommandsStore;
  /** 1-based slot-queue position of an agent, from the sessions store. */
  readonly queuePosition?: (agent: AgentId) => number | null;
  readonly factsFor?: (agent: AgentId) => AgentFacts;
  readonly onSelectCommands?: () => void;
  readonly onSelect?: (agent: Agent) => void;
};

/**
 * Agents list body: loading, empty, or nav rows (the sidebar column scrolls).
 */
export function AgentsGroupBody(props: AgentsGroupBodyProps) {
  return (
    <View class="flex-col">
      <If when={props.agents == null && props.notConnected === true}>
        <View testID="workspace-agents-offline" class="px-3 py-4">
          <Text class="text-[12px] text-fg-3">Not connected. Agents show when it returns.</Text>
        </View>
      </If>
      <If when={props.agents == null && props.loading === true && props.notConnected !== true}>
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
        <AgentList {...props} />
      </If>
    </View>
  );
}

function AgentList(props: AgentsGroupBodyProps) {
  return (
    <View testID="workspace-agent-list" class="pl-5 pb-1 gap-px">
      <Each of={props.ordered} key={(a: Agent) => a.id}>
        {(agent, index) => {
          // A row outlives many states of its agent: read the status on every use.
          const status = () =>
            mapAgentStatus(
              agent().status,
              props.queuePosition?.(agent().id) ?? null,
              props.factsFor?.(agent().id),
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
                statusLabel={status().label}
                statusKind={status().kind}
                statusTooltip={status().tooltip}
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
    </View>
  );
}
