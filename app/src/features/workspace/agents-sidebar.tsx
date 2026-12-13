import { Scroll, Text, View } from "nsh";
import type { Agent, AgentId } from "../../generated";
import { AgentNavItem, Button, EmptyState } from "../../ui";
import { mapAgentStatus } from "./agent-status";
import { sortAgents } from "./sort-agents";

export type AgentsSidebarProps = {
  readonly projectName: string;
  readonly agents: readonly Agent[] | null;
  readonly selectedId: AgentId | null;
  /** Accessor for unread counts; call inside each row for live updates. */
  readonly unreadByAgent?: () => Map<AgentId, number>;
  readonly loading?: boolean;
  readonly onBack?: () => void;
  readonly onSelect?: (agent: Agent) => void;
};

/**
 * Project header + Agents group: coordinator pinned, workers by name.
 */
export function AgentsSidebar(props: AgentsSidebarProps) {
  return (
    <View
      testID="workspace-sidebar"
      class="w-[232px] flex-none self-stretch flex flex-col bg-sidebar border-r border-sidebar-border"
    >
      <View class="flex-row items-center gap-2 px-2.5 py-2 border-b border-sidebar-border flex-none">
        <Button
          label="Back"
          size="sm"
          variant="ghost"
          testID="workspace-back"
          onPress={props.onBack}
        />
        <Text
          testID="workspace-project-name"
          class="flex-1 min-w-0 text-[13px] leading-[18px] font-semibold text-sidebar-foreground truncate"
        >
          {props.projectName}
        </Text>
      </View>

      <Text class="px-3 pt-3 pb-1.5 text-[11px] font-semibold uppercase tracking-wider text-fg-3 flex-none">
        Agents
      </Text>

      <If when={props.agents == null && props.loading === true}>
        <EmptyState
          testID="workspace-agents-loading"
          title="Loading agents"
          description="Asking the daemon for this project's agents."
          class="py-6"
        />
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
          description="Spawn a coordinator or worker to get started."
          class="py-6"
        />
      </If>

      <If when={props.agents != null && props.agents.length > 0}>
        <Scroll
          testID="workspace-agent-list"
          class="flex-1 min-h-0"
          contentClass="px-1.5 pb-3 gap-0.5"
        >
          <Each of={sortAgents(props.agents ?? [])} key={(a: Agent) => a.id}>
            {(agent) => (
              <AgentNavItem
                testID={`workspace-agent-${agent().id}`}
                name={agent().name}
                statusLabel={mapAgentStatus(agent().status).label}
                hint={mapAgentStatus(agent().status).hint}
                dotClass={mapAgentStatus(agent().status).dotClass}
                unreadCount={props.unreadByAgent?.()?.get(agent().id) ?? 0}
                selected={
                  props.selectedId != null && props.selectedId === agent().id
                }
                onPress={() => props.onSelect?.(agent())}
              />
            )}
          </Each>
        </Scroll>
      </If>
    </View>
  );
}
