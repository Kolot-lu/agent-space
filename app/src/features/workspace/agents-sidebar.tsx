import { Scroll, Text, View } from "nsh";
import type { Agent, AgentId } from "../../generated";
import { AgentNavItem, Button, EmptyState } from "../../ui";
import { mapAgentStatus } from "./agent-status";
import { sortAgents } from "./sort-agents";

export type WorkspaceSelection =
  | { readonly type: "feed" }
  | { readonly type: "tasks" }
  | { readonly type: "messages" }
  | { readonly type: "agent"; readonly id: AgentId };

export type AgentsSidebarProps = {
  readonly projectName: string;
  readonly agents: readonly Agent[] | null;
  readonly selection: WorkspaceSelection;
  /** Accessor for unread counts; call inside each row for live updates. */
  readonly unreadByAgent?: () => Map<AgentId, number>;
  /** Pending permission count for the Feed / Permissions badge. */
  readonly pendingCount?: number;
  /** Open (non-done) task count for the Tasks badge. */
  readonly openTaskCount?: number | null;
  /** Unread mailbox count for the Messages badge. */
  readonly unreadMessageCount?: number | null;
  readonly loading?: boolean;
  readonly onBack?: () => void;
  readonly onSelectFeed?: () => void;
  readonly onSelectTasks?: () => void;
  readonly onSelectMessages?: () => void;
  readonly onSelect?: (agent: Agent) => void;
};

/**
 * Project header, Feed / Tasks / Messages, then Agents group.
 */
export function AgentsSidebar(props: AgentsSidebarProps) {
  const feedSelected = () => props.selection.type === "feed";
  const tasksSelected = () => props.selection.type === "tasks";
  const messagesSelected = () => props.selection.type === "messages";
  const pending = () => props.pendingCount ?? 0;
  const openTasks = () => props.openTaskCount ?? null;
  const unreadMessages = () => props.unreadMessageCount ?? null;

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

      <View class="px-1.5 pt-2 gap-0.5 flex-none">
        <Button
          label={pending() > 0 ? `Feed · ${pending()}` : "Feed"}
          size="sm"
          variant={feedSelected() ? "default" : "ghost"}
          testID="workspace-nav-feed"
          accessibilityLabel={
            pending() > 0
              ? `Feed, ${pending()} pending permissions`
              : "Feed"
          }
          class={[
            "w-full justify-start",
            feedSelected() ? "bg-accent-soft" : "",
          ].join(" ")}
          onPress={props.onSelectFeed}
        />
        <Button
          label={
            openTasks() != null && openTasks()! > 0
              ? `Tasks · ${openTasks()}`
              : "Tasks"
          }
          size="sm"
          variant={tasksSelected() ? "default" : "ghost"}
          testID="workspace-nav-tasks"
          accessibilityLabel={
            openTasks() != null && openTasks()! > 0
              ? `Tasks, ${openTasks()} open`
              : "Tasks"
          }
          class={[
            "w-full justify-start",
            tasksSelected() ? "bg-accent-soft" : "",
          ].join(" ")}
          onPress={props.onSelectTasks}
        />
        <Button
          label={
            unreadMessages() != null && unreadMessages()! > 0
              ? `Messages · ${unreadMessages()}`
              : "Messages"
          }
          size="sm"
          variant={messagesSelected() ? "default" : "ghost"}
          testID="workspace-nav-messages"
          accessibilityLabel={
            unreadMessages() != null && unreadMessages()! > 0
              ? `Messages, ${unreadMessages()} unread`
              : "Messages"
          }
          class={[
            "w-full justify-start",
            messagesSelected() ? "bg-accent-soft" : "",
          ].join(" ")}
          onPress={props.onSelectMessages}
        />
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
          description="Send a message in Feed to start the coordinator."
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
                  props.selection.type === "agent" &&
                  props.selection.id === agent().id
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
