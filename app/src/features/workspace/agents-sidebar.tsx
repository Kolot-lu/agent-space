import { Scroll, type JSX } from "nsh";
import type { ProjectIconCache } from "../../api";
import type { Agent, AgentId, Project, ProviderInfo } from "../../generated";
import type { CommandsStore } from "../commands";
import type { SessionsStore } from "../sessions";
import { SidebarBrand, SidebarFooter, SidebarFrame, SidebarRule } from "./agents-sidebar-chrome";
import type { AgentFacts } from "./agent-status";
import { ProjectNav, type ProjectNavTarget } from "./project-nav";
import type { WorkspaceSelection } from "./workspace-selection";

export type { WorkspaceSelection } from "./workspace-selection";

export type AgentsSidebarProps = {
  readonly project: Project;
  readonly iconCache?: ProjectIconCache;
  readonly agents: readonly Agent[] | null;
  readonly selection: WorkspaceSelection;
  /** Shell part above the project (brand, devices, projects); defaults to the brand. */
  readonly top?: JSX.Element;
  /** Shell footer (Devices, Commands, Settings, Providers); defaults to the links below. */
  readonly footer?: JSX.Element;
  /** True while an app page fills the main area: no project row is highlighted. */
  readonly pageActive?: boolean;
  /** Accessor for unread counts; call inside each row for live updates. */
  readonly unreadByAgent?: () => Map<AgentId, number>;
  /** Pending permission count for the Feed badge. */
  readonly pendingCount?: number;
  /** Open (non-done) task count for the Tasks badge. */
  readonly openTaskCount?: number | null;
  /** Unread mailbox count for the Messages badge. */
  readonly unreadMessageCount?: number | null;
  /** Proposed rules count for the Rules badge (filled by another view). */
  readonly proposedRuleCount?: number | null;
  readonly pendingChangesCount?: number | null;
  /** Expanded Agents group; owned by the workspace (persists across nav). */
  readonly agentsExpanded?: boolean;
  readonly onAgentsExpandedChange?: (expanded: boolean) => void;
  readonly loading?: boolean;
  /** The device is not connected. */
  readonly notConnected?: boolean;
  /** Session-owned commands store for per-agent waiting lines. */
  readonly commandsStore?: CommandsStore;
  /** Device-wide session slots: chip and queued positions on rows. */
  readonly sessionsStore?: SessionsStore;
  readonly onNavigate?: (target: ProjectNavTarget) => void;
  readonly onSelect?: (agent: Agent) => void;
  readonly onNewAgent?: () => void;
  readonly onSelectProjects?: () => void;
  readonly onSelectCommands?: () => void;
  readonly onSelectAppSettings?: () => void;
  readonly onSelectProviders?: () => void;
  readonly providers?: readonly ProviderInfo[];
  readonly factsFor?: (agent: AgentId) => AgentFacts;
};

/**
 * Sidebar of an open project: shell top, the project section (scrolls), shell footer.
 */
export function AgentsSidebar(props: AgentsSidebarProps) {
  return (
    <SidebarFrame testID="workspace-sidebar">
      {props.top ?? <SidebarBrand onPress={props.onSelectProjects} />}
      <SidebarRule class="mt-1 mb-2" />
      <Scroll testID="workspace-sidebar-scroll" class="flex-1 min-h-0" contentClass="pb-2">
        <ProjectNav
          project={props.project}
          agents={props.agents}
          selection={props.selection}
          highlight={props.pageActive !== true}
          unreadByAgent={props.unreadByAgent}
          pendingCount={props.pendingCount ?? 0}
          openTaskCount={props.openTaskCount ?? null}
          unreadMessageCount={props.unreadMessageCount ?? null}
          proposedRuleCount={props.proposedRuleCount ?? null}
          pendingChangesCount={props.pendingChangesCount ?? null}
          agentsExpanded={props.agentsExpanded ?? true}
          onAgentsExpandedChange={props.onAgentsExpandedChange}
          loading={props.loading}
          notConnected={props.notConnected}
          commandsStore={props.commandsStore}
          sessionsStore={props.sessionsStore}
          providers={props.providers}
          factsFor={props.factsFor}
          onNavigate={(target) => props.onNavigate?.(target)}
          onSelectAgent={props.onSelect}
          onNewAgent={props.onNewAgent}
          onSelectCommands={props.onSelectCommands}
        />
      </Scroll>
      {props.footer ?? (
        <SidebarFooter
          onSelectCommands={props.onSelectCommands}
          onSelectSettings={props.onSelectAppSettings}
          onSelectProviders={props.onSelectProviders}
        />
      )}
    </SidebarFrame>
  );
}
