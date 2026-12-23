import { Text, View } from "nsh";
import { Button as NshButton, Collapsible } from "nsh/base";
import type { ProjectIconCache } from "../../api";
import type { Agent, AgentId, Project, ProviderInfo } from "../../generated";
import type { CommandsStore } from "../commands";
import { SessionSlotsChip, type SessionsStore } from "../sessions";
import { Button, Icon, IconButton } from "../../ui";
import { SidebarBrand, SidebarFooter } from "./agents-sidebar-chrome";
import { AgentsGroupBody } from "./agents-sidebar-group";
import { sortAgents } from "./sort-agents";
import type { WorkspaceSelection } from "./workspace-selection";

export type { WorkspaceSelection } from "./workspace-selection";

export type AgentsSidebarProps = {
  readonly project: Project;
  readonly iconCache?: ProjectIconCache;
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
  /** Session-owned commands store for per-agent waiting lines. */
  readonly commandsStore?: CommandsStore;
  /** Device-wide session slots: header chip and queued positions on rows. */
  readonly sessionsStore?: SessionsStore;
  /** Unused in the sidebar chrome; project exit is via the top-bar switcher. */
  readonly onBack?: () => void;
  readonly onSelectFeed?: () => void;
  readonly onSelectTasks?: () => void;
  readonly onSelectPlan?: () => void;
  readonly onSelectMessages?: () => void;
  readonly onSelectMemory?: () => void;
  readonly onSelectRules?: () => void;
  readonly onSelectSettings?: () => void;
  readonly onSelect?: (agent: Agent) => void;
  readonly onNewAgent?: () => void;
  readonly onSelectProjects?: () => void;
  readonly onSelectCommands?: () => void;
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
  const planSelected = () => props.selection.type === "plan";
  const messagesSelected = () => props.selection.type === "messages";
  const memorySelected = () => props.selection.type === "memory";
  const rulesSelected = () => props.selection.type === "rules";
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
          icon="plan"
          label="Plan"
          size="sm"
          variant={planSelected() ? "default" : "ghost"}
          testID="workspace-nav-plan"
          accessibilityLabel="Plan"
          class={[
            "w-full justify-start",
            planSelected() ? "bg-accent-soft" : "",
          ].join(" ")}
          onPress={props.onSelectPlan}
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
          icon="search"
          label="Memory"
          size="sm"
          variant={memorySelected() ? "default" : "ghost"}
          testID="workspace-nav-memory"
          accessibilityLabel="Memory"
          class={[
            "w-full justify-start",
            memorySelected() ? "bg-accent-soft" : "",
          ].join(" ")}
          onPress={props.onSelectMemory}
        />
        <Button
          icon="book"
          label="Rules"
          size="sm"
          variant={rulesSelected() ? "default" : "ghost"}
          testID="workspace-nav-rules"
          accessibilityLabel="Rules"
          class={[
            "w-full justify-start",
            rulesSelected() ? "bg-accent-soft" : "",
          ].join(" ")}
          onPress={props.onSelectRules}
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
            commandsStore={props.commandsStore}
            queuePosition={props.sessionsStore?.queuePosition}
            onSelectCommands={props.onSelectCommands}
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
        <If when={props.sessionsStore}>
          {(sessions) => (
            <View class="px-1.5 pb-1.5 flex-none flex-row">
              <SessionSlotsChip store={sessions()} agents={props.agents ?? []} />
            </View>
          )}
        </If>
      </Collapsible>
      <SidebarFooter
        onSelectProjects={props.onSelectProjects}
        onSelectCommands={props.onSelectCommands}
        onSelectSettings={props.onSelectAppSettings}
        onSelectProviders={props.onSelectProviders}
      />
    </View>
  );
}

