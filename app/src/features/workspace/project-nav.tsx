import { View } from "nsh";
import { Button as NshButton, Collapsible } from "nsh/base";
import type { Agent, AgentId, Project, ProviderInfo } from "../../generated";
import { clearChangesetPick } from "../changesets";
import type { CommandsStore } from "../commands";
import { SessionSlotsChip, type SessionsStore } from "../sessions";
import { Icon, IconButton, SideItem } from "../../ui";
import { SidebarCaption } from "./agents-sidebar-chrome";
import type { AgentFacts } from "./agent-status";
import { AgentsGroupBody } from "./agents-sidebar-group";
import { sortAgents } from "./sort-agents";
import type { WorkspaceSelection } from "./workspace-selection";

/** Destinations of the project section, in sidebar order. */
export type ProjectNavTarget = Exclude<WorkspaceSelection["type"], "agent">;

export type ProjectNavProps = {
  readonly project: Project;
  readonly agents: readonly Agent[] | null;
  readonly selection: WorkspaceSelection;
  /** False while an app page (Projects, Settings…) fills the main area. */
  readonly highlight: boolean;
  readonly unreadByAgent?: () => Map<AgentId, number>;
  readonly pendingCount: number;
  readonly openTaskCount: number | null;
  readonly unreadMessageCount: number | null;
  /** Proposed rules; another view fills it, the sidebar only shows it. */
  readonly proposedRuleCount?: number | null;
  /** Changeset items waiting for the user's approval. */
  readonly pendingChangesCount?: number | null;
  readonly agentsExpanded: boolean;
  readonly onAgentsExpandedChange?: (expanded: boolean) => void;
  readonly loading?: boolean;
  readonly notConnected?: boolean;
  readonly commandsStore?: CommandsStore;
  readonly sessionsStore?: SessionsStore;
  readonly providers?: readonly ProviderInfo[];
  readonly onNavigate: (target: ProjectNavTarget) => void;
  readonly onSelectAgent?: (agent: Agent) => void;
  readonly onNewAgent?: () => void;
  readonly onSelectCommands?: () => void;
  readonly factsFor?: (agent: AgentId) => AgentFacts;
};

type NavRow = {
  readonly target: ProjectNavTarget;
  readonly icon: "kanban" | "plan" | "message" | "shield" | "database" | "book" | "sliders";
  readonly label: string;
};

const ROWS_AFTER_AGENTS: readonly NavRow[] = [
  { target: "tasks", icon: "kanban", label: "Tasks" },
  { target: "plan", icon: "plan", label: "Plan" },
  { target: "messages", icon: "message", label: "Messages" },
  { target: "changes", icon: "shield", label: "Changes" },
  { target: "memory", icon: "database", label: "Memory" },
  { target: "rules", icon: "book", label: "Rules" },
  { target: "settings", icon: "sliders", label: "Project settings" },
];

const positive = (value: number | null | undefined): number | null =>
  value != null && value > 0 ? value : null;

/** Count text and spoken label of one row, or null when it has no badge. */
function rowCount(row: NavRow, props: ProjectNavProps): { text: string; spoken: string } | null {
  if (row.target === "tasks") {
    const n = positive(props.openTaskCount);
    return n == null ? null : { text: String(n), spoken: `${row.label}, ${n} open` };
  }
  if (row.target === "messages") {
    const n = positive(props.unreadMessageCount);
    return n == null ? null : { text: `${n} new`, spoken: `${row.label}, ${n} unread` };
  }
  if (row.target === "changes") {
    const n = positive(props.pendingChangesCount);
    return n == null ? null : { text: String(n), spoken: `${row.label}, ${n} waiting for approval` };
  }
  if (row.target === "rules") {
    const n = positive(props.proposedRuleCount);
    return n == null ? null : { text: String(n), spoken: `${row.label}, ${n} proposed` };
  }
  return null;
}

/**
 * Project part of the sidebar: caption, Feed, Agents (page + expandable list), Tasks … Project settings.
 */
export function ProjectNav(props: ProjectNavProps) {
  const on = (target: ProjectNavTarget): boolean =>
    props.highlight && props.selection.type === target;
  const pending = (): number => props.pendingCount;
  const ordered = () => sortAgents(props.agents ?? []);
  const agentCount = (): number => props.agents?.length ?? 0;
  return (
    <View testID="workspace-project-nav" class="gap-0.5">
      <SidebarCaption label={props.project.name} testID="workspace-project-caption" />
      <SideItem
        icon="feed"
        label="Feed"
        count={pending() > 0 ? String(pending()) : null}
        countTone="attention"
        selected={on("feed")}
        testID="workspace-nav-feed"
        accessibilityLabel={pending() > 0 ? `Feed, ${pending()} pending permissions` : "Feed"}
        onPress={() => props.onNavigate("feed")}
      />
      <Collapsible
        open={props.agentsExpanded}
        class="flex-col"
        content={
          <View class="flex-col">
            <If when={props.sessionsStore}>
              {(sessions) => (
                <View class="pl-5 pb-1 flex-row">
                  <SessionSlotsChip store={sessions()} agents={props.agents ?? []} />
                </View>
              )}
            </If>
            <AgentsGroupBody
              agents={props.agents}
              loading={props.loading}
              notConnected={props.notConnected}
              selection={props.highlight ? props.selection : { type: "feed" }}
              unreadByAgent={props.unreadByAgent}
              ordered={ordered()}
              providers={props.providers}
              factsFor={props.factsFor}
              commandsStore={props.commandsStore}
              queuePosition={props.sessionsStore?.queuePosition}
              onSelectCommands={props.onSelectCommands}
              onSelect={props.onSelectAgent}
            />
          </View>
        }
      >
        <View class="flex-row items-center">
          <NshButton
            testID="workspace-agents-toggle"
            accessibilityLabel={props.agentsExpanded ? "Collapse agents" : "Expand agents"}
            accessibilityState={{ expanded: props.agentsExpanded }}
            onPress={() => props.onAgentsExpandedChange?.(!props.agentsExpanded)}
            class="w-[18px] h-7 items-center justify-center rounded-(--radius) hover:bg-surface-3 active:bg-surface-2"
          >
            <Icon
              name={props.agentsExpanded ? "chev-down" : "chev-right"}
              size={12}
              color="fg-3"
              decorative
            />
          </NshButton>
          <SideItem
            icon="bot"
            label="Agents"
            count={agentCount() > 0 ? String(agentCount()) : null}
            countTone={props.agentsExpanded ? "hint" : "neutral"}
            selected={on("agents")}
            testID="workspace-nav-agents"
            class="flex-1 pl-1.5"
            onPress={() => props.onNavigate("agents")}
          />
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
        </View>
      </Collapsible>
      <Each of={ROWS_AFTER_AGENTS} key={(row) => row.target}>
        {(row) => (
          <SideItem
            icon={row().icon}
            label={row().label}
            count={rowCount(row(), props)?.text ?? null}
            countTone={row().target === "rules" || row().target === "changes" ? "attention" : "neutral"}
            selected={on(row().target)}
            testID={`workspace-nav-${row().target}`}
            accessibilityLabel={rowCount(row(), props)?.spoken ?? row().label}
            onPress={() => {
              if (row().target === "changes") {
                clearChangesetPick();
              }
              props.onNavigate(row().target);
            }}
          />
        )}
      </Each>
    </View>
  );
}
