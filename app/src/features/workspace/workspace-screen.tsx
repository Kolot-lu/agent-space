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
import type { SessionsStore } from "../sessions";
import { countUnreadMessages } from "../messages";
import { NewAgentSheet } from "../new-agent";
import type { ProviderSetupStore } from "../providers";
import { createModelCatalog, type ProjectSettingsSection } from "../settings";
import { createPendingPermissionsStore } from "../permissions";
import { QuickSwitcher } from "../switcher";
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
import type { WorkspaceDevice } from "./agent-side-panel";
import { WorkspacePanes } from "./workspace-panes";
import { createWorkspaceNav } from "./workspace-nav";

export type WorkspaceScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly iconCache?: ProjectIconCache;
  /** Session-owned commands store (waiting lines on agent rows). */
  readonly commandsStore?: CommandsStore;
  /** Session-owned agent session slots (sidebar chip, queued / asleep states). */
  readonly sessionsStore?: SessionsStore;
  readonly onBack?: () => void;
  readonly onProviders?: () => void;
  readonly onSettings?: () => void;
  readonly onCommands?: () => void;
  /** From the provider setup store for Models / New agent chips. */
  readonly isReady?: (provider: string) => boolean;
  /** Provider setup store: inline sign-in in the New agent sheet. */
  readonly providerSetup?: ProviderSetupStore;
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
  readonly projectSettingsSection?: ProjectSettingsSection | null;
  readonly onProjectSettingsSectionApplied?: () => void;
  /** When true, open the Memory pane (from Settings › Data). */
  readonly openMemory?: boolean;
  readonly onOpenMemoryApplied?: () => void;
  /** Remote device of this session; omitted on this device. */
  readonly device?: WorkspaceDevice;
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
  const requestedSettingsSection = signal<ProjectSettingsSection | null>(
    props.projectSettingsSection ?? null,
  );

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
  const nav = createWorkspaceNav({
    agents,
    selection,
    error,
    setSwitcherOpen,
    setNewAgentOpen: (open) => newAgentOpen.set(open),
  });
  effect(() => {
    void refreshWorkspace(props.client, props.project, store);
    void catalog.loadProviders().catch(() => undefined);
  });

  const openSettingsSection = (section: ProjectSettingsSection): void => {
    requestedSettingsSection.set(section);
    nav.clearAndSelect({ type: "settings" });
  };
  effect(() => {
    const section = props.projectSettingsSection;
    if (section == null) {
      return;
    }
    openSettingsSection(section);
    props.onProjectSettingsSectionApplied?.();
  });
  effect(() => {
    if (props.openMemory !== true) {
      return;
    }
    nav.clearAndSelect({ type: "memory" });
    props.onOpenMemoryApplied?.();
  });
  effect(() => {
    if (selection().type !== "settings" && props.projectSettingsSection == null) {
      requestedSettingsSection.set(null);
    }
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
      nav.selectAgentById(first.agent_id);
    };
    props.onBindOpenFirstPending?.(openFirst);
    cleanup(() => props.onBindOpenFirstPending?.(null));
  });

  effect(() => {
    props.onBindOpenWaitingAgent?.(nav.selectAgentById);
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
    selectAgent: nav.selectAgent,
    agents: () => agents(),
  });

  function onAgentCreated(agent: Agent): void {
    upsertAgent(agents, agent);
    nav.selectAgent(agent);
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
        sessionsStore={props.sessionsStore}
        onBack={props.onBack}
        onSelectFeed={() => nav.clearAndSelect({ type: "feed" })}
        onSelectTasks={() => nav.clearAndSelect({ type: "tasks" })}
        onSelectPlan={() => nav.clearAndSelect({ type: "plan" })}
        onSelectMessages={() => nav.clearAndSelect({ type: "messages" })}
        onSelectMemory={() => nav.clearAndSelect({ type: "memory" })}
        onSelectRules={() => nav.clearAndSelect({ type: "rules" })}
        onSelectSettings={() => nav.clearAndSelect({ type: "settings" })}
        onSelect={nav.selectAgent}
        onNewAgent={nav.openNewAgent}
        onSelectProjects={props.onBack}
        onSelectCommands={props.onCommands}
        onSelectAppSettings={props.onSettings}
        onSelectProviders={props.onProviders}
        providers={catalog.providers() ?? []}
      />
      <WorkspacePanes
        device={props.device}
        project={props.project}
        client={props.client}
        store={store}
        flags={flags}
        selection={selection()}
        agents={agents() ?? []}
        coordinator={nav.coordinator()}
        selectedAgent={nav.selectedAgent()}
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
        sessionsStore={props.sessionsStore}
        onSelectCommands={props.onCommands}
        onSelectAgentById={nav.selectAgentById}
        onSelectRules={() => nav.clearAndSelect({ type: "rules" })}
        onOpenRepositories={() => openSettingsSection("repositories")}
        providers={catalog.providers() ?? []}
        onSetupProvider={props.onProviders}
        isReady={props.isReady}
        onProjectRemoved={props.onBack}
        limits={props.limits}
        limitsNowMs={props.limitsNowMs}
        projectSettingsSection={requestedSettingsSection()}
      />
      <QuickSwitcher
        open={switcherOpen()}
        agents={agents() ?? []}
        tasks={tasks() ?? []}
        onOpenChange={setSwitcherOpen}
        onSelectScreen={nav.selectScreen}
        onSelectAgent={nav.selectAgent}
        onSelectTask={() => nav.clearAndSelect({ type: "tasks" })}
        onNewAgent={nav.openNewAgent}
      />
      <NewAgentSheet
        open={newAgentOpen()}
        client={props.client}
        project={props.project.id}
        existingNames={nav.existingNames()}
        onOpenChange={(open) => newAgentOpen.set(open)}
        onCreated={onAgentCreated}
        onSetupProvider={props.onProviders}
        isReady={props.isReady}
        providerSetup={props.providerSetup}
      />
    </View>
  );
}
