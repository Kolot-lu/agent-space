import { Scroll, Text, View, keymap } from "nsh";
import { Button as NshButton, Collapsible } from "nsh/base";
import type { Agent, AgentId, ProviderInfo } from "../../generated";
import { AgentNavItem, Button, EmptyState, Icon, IconButton, displayNameOf } from "../../ui";
import { SidebarBrand, SidebarFooter } from "./agents-sidebar-chrome";
import { limitResumeHint, mapAgentStatus } from "./agent-status";
import { sortAgents } from "./sort-agents";

export type WorkspaceSelection =
  | { readonly type: "feed" }
  | { readonly type: "tasks" }
  | { readonly type: "messages" }
  | { readonly type: "settings" }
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
  /** Expanded Agents group; owned by the workspace (persists across nav). */
  readonly agentsExpanded?: boolean;
  readonly onAgentsExpandedChange?: (expanded: boolean) => void;
  readonly loading?: boolean;
  readonly onBack?: () => void;
  readonly onSelectFeed?: () => void;
  readonly onSelectTasks?: () => void;
  readonly onSelectMessages?: () => void;
  readonly onSelectSettings?: () => void;
  readonly onSelect?: (agent: Agent) => void;
  readonly onNewAgent?: () => void;
  readonly onSelectProjects?: () => void;
  readonly onSelectAppSettings?: () => void;
  readonly onSelectProviders?: () => void;
  readonly providers?: readonly ProviderInfo[];
};

/**
 * Project header, Feed / Tasks / Messages, then expandable Agents group.
 */
export function AgentsSidebar(props: AgentsSidebarProps) {
  const feedSelected = () => props.selection.type === "feed";
  const tasksSelected = () => props.selection.type === "tasks";
  const messagesSelected = () => props.selection.type === "messages";
  const settingsSelected = () => props.selection.type === "settings";
  const pending = () => props.pendingCount ?? 0;
  const openTasks = () => props.openTaskCount ?? null;
  const unreadMessages = () => props.unreadMessageCount ?? null;
  const agentsExpanded = () => props.agentsExpanded ?? true;
  const agentCount = () => props.agents?.length ?? 0;
  const ordered = () => sortAgents(props.agents ?? []);

  function toggleAgents(): void {
    props.onAgentsExpandedChange?.(!agentsExpanded());
  }

  return (
    <View
      testID="workspace-sidebar"
      class="w-[232px] flex-none self-stretch flex flex-col bg-sidebar border-r border-sidebar-border"
    >
      <SidebarBrand />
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
          icon="feed"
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
          icon="kanban"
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
          icon="message"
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
        <Button
          icon="sliders"
          label="Settings"
          size="sm"
          variant={settingsSelected() ? "default" : "ghost"}
          testID="workspace-nav-settings"
          accessibilityLabel="Settings"
          class={[
            "w-full justify-start",
            settingsSelected() ? "bg-accent-soft" : "",
          ].join(" ")}
          onPress={props.onSelectSettings}
        />
      </View>

      <Collapsible
        open={agentsExpanded()}
        class="flex-1 min-h-0 flex flex-col"
        content={
          <AgentsGroupBody
            agents={props.agents}
            loading={props.loading}
            selection={props.selection}
            unreadByAgent={props.unreadByAgent}
            ordered={ordered()}
            providers={props.providers}
            onSelect={props.onSelect}
          />
        }
      >
        <View class="flex-row items-center px-1.5 pt-3 pb-1.5 flex-none gap-0.5">
          <NshButton
            testID="workspace-agents-toggle"
            accessibilityLabel={
              agentsExpanded() ? "Collapse agents" : "Expand agents"
            }
            accessibilityState={{ expanded: agentsExpanded() }}
            onPress={toggleAgents}
            class="w-[18px] h-[18px] items-center justify-center rounded-(--radius) hover:bg-surface-2 active:bg-surface-3"
          >
            <Icon
              name={agentsExpanded() ? "chev-down" : "chev-right"}
              size={12}
              color="fg-3"
              decorative
            />
          </NshButton>
          <Text class="flex-1 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
            Agents
          </Text>
          <If when={props.onNewAgent != null}>
            <IconButton
              accessibilityLabel="New agent"
              testID="workspace-agents-new"
              variant="ghost"
              size="sm"
              icon="plus"
              onPress={props.onNewAgent}
            />
          </If>
          <If when={!agentsExpanded() && agentCount() > 0}>
            <Text
              testID="workspace-agents-collapsed-count"
              class="text-[11px] font-semibold text-fg-3 tabular-nums px-1"
            >
              {String(agentCount())}
            </Text>
          </If>
        </View>
      </Collapsible>
      <SidebarFooter
        onSelectProjects={props.onSelectProjects}
        onSelectSettings={props.onSelectAppSettings}
        onSelectProviders={props.onSelectProviders}
      />
    </View>
  );
}

type AgentsGroupBodyProps = {
  readonly agents: readonly Agent[] | null;
  readonly loading?: boolean;
  readonly selection: WorkspaceSelection;
  readonly unreadByAgent?: () => Map<AgentId, number>;
  readonly ordered: readonly Agent[];
  readonly providers?: readonly ProviderInfo[];
  readonly onSelect?: (agent: Agent) => void;
};

function AgentsGroupBody(props: AgentsGroupBodyProps) {
  return (
    <View class="flex-1 min-h-0 flex flex-col">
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
                  unreadCount={
                    props.unreadByAgent?.()?.get(agent().id) ?? 0
                  }
                  limitHint={limitResumeHint(agent().status)}
                  shortcutHint={
                    n <= 9 ? keymap.label(`mod+${n}`) : null
                  }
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
              );
            }}
          </Each>
        </Scroll>
      </If>
    </View>
  );
}
