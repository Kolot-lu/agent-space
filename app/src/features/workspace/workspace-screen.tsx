import { View, cleanup, effect, signal } from "nsh";
import type { DaemonClient, ProjectIconCache } from "../../api";
import type {
  Agent,
  AgentId,
  LimitState,
  Message,
  PermissionRequest,
  Project,
  Task,
} from "../../generated";
import type { CommandsStore } from "../commands";
import { countUnreadMessages } from "../messages";
import { NewAgentSheet } from "../new-agent";
import { createModelCatalog } from "../settings";
import { createPendingPermissionsStore } from "../permissions";
import { QuickSwitcher, type SwitcherScreenId } from "../switcher";
import { countOpenTasks } from "../tasks";
import {
  AgentsSidebar,
  type WorkspaceSelection,
} from "./agents-sidebar";
import { applyWorkspaceEvent, upsertAgent } from "./workspace-events";
import { bindWorkspaceShortcuts } from "./workspace-shortcuts";
import { type WorkspaceBusy } from "./workspace-actions";
import {
  ensureMessagesLoaded,
  ensureTasksLoaded,
  refreshPermissions,
  refreshWorkspace,
  syncUnreadFromMessages,
  type WorkspaceSignals,
} from "./workspace-data";
import { WorkspacePanes } from "./workspace-panes";

export type WorkspaceScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly iconCache?: ProjectIconCache;
  /** Session-owned commands store (waiting lines on agent rows). */
  readonly commandsStore?: CommandsStore;
  readonly onBack?: () => void;
  readonly onProviders?: () => void;
  readonly onSettings?: () => void;
  readonly onCommands?: () => void;
  /** From the provider setup store for Models / New agent chips. */
  readonly isReady?: (provider: string) => boolean;
  /** Controlled quick switcher open state (top bar ⌘K). */
  readonly switcherOpen?: boolean;
  readonly onSwitcherOpenChange?: (open: boolean) => void;
  /** Reports pending permission count to the shell top bar. */
  readonly onPendingCountChange?: (count: number) => void;
  /** Registers "open first agent with a pending request" for the top bar. */
  readonly onBindOpenFirstPending?: (handler: (() => void) | null) => void;
  /** Active provider limits from the session. */
  readonly limits?: readonly LimitState[];
  readonly limitsNowMs?: number;
  /** Registers "open waiting agent by id" for top-bar limit chips. */
  readonly onBindOpenWaitingAgent?: (
    handler: ((agentId: AgentId) => void) | null,
  ) => void;
};

/**
 * Project workspace: Feed, Tasks, Messages, agents sidebar, agent detail.
 */
export function WorkspaceScreen(props: WorkspaceScreenProps) {
  const agents = signal<Agent[] | null>(null);
  const tasks = signal<Task[] | null>(null);
  const messages = signal<Message[] | null>(null);
  const selection = signal<WorkspaceSelection>({ type: "feed" });
  const agentsExpanded = signal(true);
  const localSwitcherOpen = signal(false);
  const newAgentOpen = signal(false);

  function switcherOpen(): boolean {
    return props.switcherOpen ?? localSwitcherOpen();
  }

  function setSwitcherOpen(open: boolean): void {
    if (props.switcherOpen === undefined) {
      localSwitcherOpen.set(open);
    }
    props.onSwitcherOpenChange?.(open);
  }
  const loading = signal(true);
  const tasksLoading = signal(false);
  const messagesLoading = signal(false);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const unreadByAgent = signal<Map<AgentId, number>>(new Map());
  const pending = signal<PermissionRequest[]>([]);
  const answeringId = signal<string | null>(null);
  const answerError = signal<string | null>(null);
  const catalog = createModelCatalog(props.client);
  const pendingStore = createPendingPermissionsStore(
    () => pending(),
    (next) => pending.set(next),
  );
  const store: WorkspaceSignals = {
    agents,
    tasks,
    messages,
    selection,
    loading,
    tasksLoading,
    messagesLoading,
    error,
    unreadByAgent,
    pendingStore,
  };
  const flags: WorkspaceBusy = {
    busy,
    error,
    answeringId,
    answerError,
    agents,
  };

  effect(() => {
    void refreshWorkspace(props.client, props.project, store);
    void catalog.loadProviders().catch(() => undefined);
  });

  effect(() => {
    props.onPendingCountChange?.(pending().length);
  });

  effect(() => {
    const openFirst = (): void => {
      const first = pending()[0];
      if (first == null) {
        return;
      }
      selectAgentById(first.agent_id);
    };
    props.onBindOpenFirstPending?.(openFirst);
    cleanup(() => props.onBindOpenFirstPending?.(null));
  });

  effect(() => {
    props.onBindOpenWaitingAgent?.(selectAgentById);
    cleanup(() => props.onBindOpenWaitingAgent?.(null));
  });

  effect(() => {
    const sel = selection();
    if (sel.type === "tasks") {
      void ensureTasksLoaded(props.client, props.project, store);
    }
    if (sel.type === "messages") {
      void ensureMessagesLoaded(props.client, props.project, store);
    }
  });

  effect(() => {
    const unsubscribe = props.client.subscribe((event) => {
      applyWorkspaceEvent(
        event,
        agents,
        selection,
        props.project.id,
        pendingStore,
        messages,
        tasks,
        () => syncUnreadFromMessages(store),
        () => {
          void refreshPermissions(props.client, props.project, store);
        },
      );
    });
    cleanup(unsubscribe);
  });

  bindWorkspaceShortcuts({
    toggleSwitcher: () => setSwitcherOpen(!switcherOpen()),
    selectAgent,
    agents: () => agents(),
  });

  function coordinator(): Agent | null {
    return agents()?.find((a) => a.kind === "coordinator") ?? null;
  }

  function selectedAgent(): Agent | null {
    const sel = selection();
    if (sel.type !== "agent") {
      return null;
    }
    return agents()?.find((a) => a.id === sel.id) ?? null;
  }

  function selectAgent(agent: Agent): void {
    error.set(null);
    if (agent.kind === "coordinator") {
      selection.set({ type: "feed" });
      return;
    }
    selection.set({ type: "agent", id: agent.id });
  }

  function selectAgentById(agentId: AgentId): void {
    const agent = agents()?.find((a) => a.id === agentId);
    if (agent != null) {
      selectAgent(agent);
    }
  }

  function clearAndSelect(next: WorkspaceSelection): void {
    error.set(null);
    selection.set(next);
  }

  function selectScreen(id: SwitcherScreenId): void {
    clearAndSelect({ type: id });
  }

  function openNewAgent(): void {
    setSwitcherOpen(false);
    newAgentOpen.set(true);
  }

  function onAgentCreated(agent: Agent): void {
    upsertAgent(agents, agent);
    selectAgent(agent);
  }

  function existingNames(): readonly string[] {
    return (agents() ?? []).map((agent) => agent.name);
  }

  return (
    <View testID="workspace-root" class="flex-1 flex-row bg-background">
      <AgentsSidebar
        project={props.project}
        iconCache={props.iconCache}
        agents={agents()}
        selection={selection()}
        unreadByAgent={unreadByAgent}
        pendingCount={pending().length}
        openTaskCount={tasks() != null ? countOpenTasks(tasks()!) : null}
        unreadMessageCount={
          messages() != null ? countUnreadMessages(messages()!) : null
        }
        agentsExpanded={agentsExpanded()}
        onAgentsExpandedChange={(expanded) => agentsExpanded.set(expanded)}
        loading={loading()}
        commandsStore={props.commandsStore}
        onBack={props.onBack}
        onSelectFeed={() => clearAndSelect({ type: "feed" })}
        onSelectTasks={() => clearAndSelect({ type: "tasks" })}
        onSelectMessages={() => clearAndSelect({ type: "messages" })}
        onSelectSettings={() => clearAndSelect({ type: "settings" })}
        onSelect={selectAgent}
        onNewAgent={openNewAgent}
        onSelectProjects={props.onBack}
        onSelectCommands={props.onCommands}
        onSelectAppSettings={props.onSettings}
        onSelectProviders={props.onProviders}
        providers={catalog.providers() ?? []}
      />
      <WorkspacePanes
        project={props.project}
        client={props.client}
        store={store}
        flags={flags}
        selection={selection()}
        agents={agents() ?? []}
        coordinator={coordinator()}
        selectedAgent={selectedAgent()}
        tasks={tasks()}
        messages={messages()}
        pending={pending()}
        answeringId={answeringId()}
        answerError={answerError()}
        busy={busy()}
        error={error()}
        iconCache={props.iconCache}
        loading={loading()}
        tasksLoading={tasksLoading()}
        messagesLoading={messagesLoading()}
        commandsStore={props.commandsStore}
        onSelectCommands={props.onCommands}
        onSelectAgentById={selectAgentById}
        providers={catalog.providers() ?? []}
        onSetupProvider={props.onProviders}
        isReady={props.isReady}
        onProjectRemoved={props.onBack}
        limits={props.limits}
        limitsNowMs={props.limitsNowMs}
      />
      <QuickSwitcher
        open={switcherOpen()}
        agents={agents() ?? []}
        tasks={tasks() ?? []}
        onOpenChange={setSwitcherOpen}
        onSelectScreen={selectScreen}
        onSelectAgent={selectAgent}
        onSelectTask={() => clearAndSelect({ type: "tasks" })}
        onNewAgent={openNewAgent}
      />
      <NewAgentSheet
        open={newAgentOpen()}
        client={props.client}
        project={props.project.id}
        existingNames={existingNames()}
        onOpenChange={(open) => newAgentOpen.set(open)}
        onCreated={onAgentCreated}
        onSetupProvider={props.onProviders}
        isReady={props.isReady}
      />
    </View>
  );
}
