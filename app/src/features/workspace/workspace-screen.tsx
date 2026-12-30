import { View, cleanup, computed, effect, signal, untracked } from "nsh";
import type {
  Agent,
  AgentId,
  Message,
  PermissionRequest,
  Project,
  Task,
  TaskId,
} from "../../generated";
import { createLastRead, watchLink } from "../../api";
import { loadWhen } from "../../ui";
import { createChangesSection } from "../changesets";
import { countUnreadMessages } from "../messages";
import { NewAgentSheet } from "../new-agent";
import { createModelCatalog, type ProjectSettingsSection } from "../settings";
import { createPendingPermissionsStore } from "../permissions";
import { createQuestionDialog, createUserQuestions, QuestionDialog } from "../questions";
import { createProposedRuleCount } from "../rules";
import { QuickSwitcher } from "../switcher";
import { agentFacts, type AgentFacts } from "./agent-status";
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
import type { WorkspaceScreenProps } from "./workspace-screen-props";
import { WorkspacePanes } from "./workspace-panes";
import { RemoveAgentDialog } from "./remove-agent-dialog";
import { createWorkspaceNav } from "./workspace-nav";

export type { WorkspaceScreenProps } from "./workspace-screen-props";

const lastAgents = createLastRead<{ agents: Agent[]; removed: Agent[] }>();

/**
 * Project workspace: Feed, Tasks, Messages, agents sidebar, agent detail.
 */
export function WorkspaceScreen(props: WorkspaceScreenProps) {
  const read = untracked(() => lastAgents.get(props.client, props.project.id));
  const agents = signal<Agent[] | null>(read?.agents ?? null);
  const removed = signal<Agent[]>(read?.removed ?? []);
  /** Present and removed agents, for naming who did something. */
  const roster = computed(() => [...(agents() ?? []), ...removed()]);
  const removing = signal<Agent | null>(null);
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
  const questions = createUserQuestions({
    client: () => props.client,
    projectId: () => props.project.id,
  });
  /** What "Needs you" holds: the sidebar and the top bar show the same number. */
  const needsYou = (): number => pending().length + questions().length;
  const factsFor = (agent: AgentId): AgentFacts =>
    agentFacts(agent, pending(), questions(), props.commandsStore?.runs() ?? []);
  const highlightQuestionId = signal<string | null>(null);
  const questionDialog = createQuestionDialog();
  const answeringId = signal<string | null>(null);
  const answerError = signal<string | null>(null);
  const catalog = createModelCatalog(() => props.client);
  const proposedRules = createProposedRuleCount(() => props.client, () => props.project.id);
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
    removed,
  };
  const flags: WorkspaceBusy = {
    busy,
    error,
    answeringId,
    answerError,
    agents,
  };
  const navSelection = Object.assign(() => selection(), {
    set: (value: WorkspaceSelection): void => {
      selection.set(value);
      props.onShowProject?.();
    },
  });
  const nav = createWorkspaceNav({
    agents,
    selection: navSelection,
    error,
    setSwitcherOpen,
    setNewAgentOpen: (open) => newAgentOpen.set(open),
  });
  const changes = createChangesSection({
    client: () => props.client,
    project: () => props.project.id,
    show: () => nav.clearAndSelect({ type: "changes" }),
  });
  // Lists are read again for another project or client, not for a saved copy of this one.
  const projectId = computed(() => props.project.id);
  // A lost link that returns reads the lists again, without switching projects.
  const link = watchLink(() => props.client);
  const offline = (): string | null =>
    link.up() ? null : `Sending is off until ${props.device?.name ?? "This computer"} is back.`;
  const shownError = (): string | null => (link.up() ? error() : null);
  loadWhen(
    () => ({ client: props.client, id: projectId(), back: link.returns() }),
    ({ client }) =>
      Promise.all([
        refreshWorkspace(client, untracked(() => props.project), store),
        catalog.loadProviders().catch(() => undefined),
      ]),
  );

  effect(() => {
    const list = agents();
    const gone = removed();
    const id = projectId();
    // Right after a project or client change the list is still the previous one's.
    if (list != null && list.every((agent) => agent.project_id === id)) {
      lastAgents.set(untracked(() => props.client), id, { agents: list, removed: gone });
    }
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
    // Written after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      openSettingsSection(section);
      props.onProjectSettingsSectionApplied?.();
    });
  });
  effect(() => {
    if (props.openMemory !== true) {
      return;
    }
    queueMicrotask(() => {
      nav.clearAndSelect({ type: "memory" });
      props.onOpenMemoryApplied?.();
    });
  });
  effect(() => {
    if (selection().type !== "settings" && props.projectSettingsSection == null) {
      // Written after this run: the effect must not write a signal itself.
      queueMicrotask(() => requestedSettingsSection.set(null));
    }
  });
  function showQuestion(id: string): void {
    highlightQuestionId.set(id);
    nav.clearAndSelect({ type: "feed" });
  }
  effect(() => {
    const id = props.openQuestionId;
    if (id == null) {
      return;
    }
    // Written after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      showQuestion(id);
      questionDialog.open(id);
      props.onOpenQuestionApplied?.();
    });
  });
  const taskToOpen = signal<TaskId | null>(null);
  effect(() => {
    const target = props.openTarget;
    if (target == null) {
      return;
    }
    // Written after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (target.kind === "agent") {
        nav.selectAgentById(target.id as AgentId);
      } else {
        taskToOpen.set(target.id as TaskId);
        nav.clearAndSelect({ type: "tasks" });
      }
      props.onOpenTargetApplied?.();
    });
  });
  const unbindPendingCount = props.bindPendingCount?.(needsYou);
  cleanup(() => unbindPendingCount?.());

  effect(() => {
    // The top bar's count opens the list it counts, on whatever screen the user is.
    const openFirst = (): void => {
      if (needsYou() === 0) {
        return;
      }
      const question = pending().length === 0 ? questions()[0] : undefined;
      if (question != null) {
        showQuestion(question.id);
      } else {
        nav.clearAndSelect({ type: "feed" });
      }
    };
    props.onBindOpenFirstPending?.(openFirst);
    cleanup(() => props.onBindOpenFirstPending?.(null));
  });

  effect(() => {
    props.onBindOpenWaitingAgent?.(nav.selectAgentById);
    cleanup(() => props.onBindOpenWaitingAgent?.(null));
  });

  loadWhen(
    () => {
      const kind = selection().type;
      return kind === "tasks" || kind === "messages"
        ? { kind, client: props.client, id: projectId(), back: link.returns() }
        : null;
    },
    ({ kind, client }) => {
      const project = untracked(() => props.project);
      return kind === "tasks"
        ? ensureTasksLoaded(client, project, store)
        : ensureMessagesLoaded(client, project, store);
    },
  );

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
        removed,
      );
    });
    cleanup(unsubscribe);
  });

  // Removed from another window while the question is open: there is nothing left to ask.
  effect(() => {
    const id = removing()?.id;
    if (id != null && removed().some((agent) => agent.id === id)) {
      // Written after this run: the effect must not write a signal itself.
      queueMicrotask(() => removing.set(null));
    }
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
        top={props.sidebarTop}
        footer={props.sidebarFooter}
        pageActive={props.pageActive === true}
        unreadByAgent={unreadByAgent}
        pendingCount={needsYou()}
        openTaskCount={tasks() != null ? countOpenTasks(tasks()!) : null}
        unreadMessageCount={
          messages() != null ? countUnreadMessages(messages()!) : null
        }
        proposedRuleCount={proposedRules()}
        pendingChangesCount={changes.pendingCount()}
        agentsExpanded={agentsExpanded()}
        onAgentsExpandedChange={(expanded) => agentsExpanded.set(expanded)}
        loading={loading()}
        notConnected={!link.up()}
        commandsStore={props.commandsStore}
        sessionsStore={props.sessionsStore}
        onNavigate={(target) => nav.clearAndSelect({ type: target })}
        onSelect={nav.selectAgent}
        onNewAgent={nav.openNewAgent}
        onSelectProjects={props.onBack}
        onSelectCommands={props.onCommands}
        onSelectAppSettings={props.onSettings}
        onSelectProviders={props.onProviders}
        providers={catalog.providers() ?? []}
        factsFor={factsFor}
      />
      <If when={props.pageActive === true}>
        <View testID="workspace-page" class="flex-1 min-w-0 min-h-0 flex-col overflow-hidden">
          {props.children}
        </View>
      </If>
      <If when={props.pageActive !== true}>
        <WorkspacePanes
          device={props.device}
          project={props.project}
          client={props.client}
          store={store}
          flags={flags}
          selection={selection()}
          agents={agents() ?? []}
          roster={roster()}
          onRemoveAgent={(agent) => removing.set(agent)}
          coordinator={nav.coordinator()}
          selectedAgent={nav.selectedAgent()}
          tasks={tasks()}
          messages={messages()}
          pending={pending()}
          questions={questions}
          factsFor={factsFor}
          highlightQuestionId={highlightQuestionId()}
          questionDialog={questionDialog}
          answeringId={answeringId()}
          answerError={answerError()}
          busy={busy()}
          error={shownError()}
          offline={offline()}
          iconCache={props.iconCache}
          loading={loading() && link.up()}
          tasksLoading={tasksLoading() && link.up()}
          messagesLoading={messagesLoading() && link.up()}
          commandsStore={props.commandsStore}
          sessionsStore={props.sessionsStore}
          onSelectCommands={props.onCommands}
          onSelectAgentById={nav.selectAgentById}
          openTaskId={taskToOpen()}
          onSelectRules={() => nav.clearAndSelect({ type: "rules" })}
          onOpenRepositories={() => openSettingsSection("repositories")}
          onSelectFeed={() => nav.clearAndSelect({ type: "feed" })}
          onOpenSettingsSection={openSettingsSection}
          providers={catalog.providers() ?? []}
          onSetupProvider={props.onProviders}
          isReady={props.isReady}
          onProjectRemoved={props.onBack}
          limits={props.limits}
          limitsNowMs={props.limitsNowMs}
          projectSettingsSection={requestedSettingsSection()}
          onNewAgent={nav.openNewAgent}
        />
      </If>
      <QuestionDialog
        dialog={questionDialog}
        client={props.client}
        questions={questions()}
        agents={agents() ?? []}
        tasks={tasks()}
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
        factsFor={factsFor}
      />
      <If when={removing()}>
        {(agent) => (
          <RemoveAgentDialog client={props.client} agent={agent()} onClose={() => removing.set(null)} />
        )}
      </If>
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
