import { Text, View, cleanup, effect, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type {
  Agent,
  AgentId,
  Message,
  PermissionMode,
  PermissionRequest,
  Project,
  Task,
} from "../../generated";
import { MessagesScreen, countUnreadMessages } from "../messages";
import { createPendingPermissionsStore } from "../permissions";
import { ProjectAgentsSettings } from "../settings";
import { QuickSwitcher, type SwitcherScreenId } from "../switcher";
import { TasksScreen, countOpenTasks } from "../tasks";
import { AgentDetail } from "./agent-detail";
import {
  AgentsSidebar,
  type WorkspaceSelection,
} from "./agents-sidebar";
import { FeedScreen } from "./feed";
import {
  answerPermissionRequest,
  controlAgent,
  sendCoordinatorMessage,
  sendToAgent,
  type WorkspaceBusy,
} from "./workspace-actions";
import {
  ensureMessagesLoaded,
  ensureTasksLoaded,
  refreshPermissions,
  refreshWorkspace,
  syncUnreadFromMessages,
  type WorkspaceSignals,
} from "./workspace-data";
import { applyWorkspaceEvent } from "./workspace-events";
import { bindWorkspaceShortcuts } from "./workspace-shortcuts";

export type WorkspaceScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly onBack?: () => void;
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
  const switcherOpen = signal(false);
  const loading = signal(true);
  const tasksLoading = signal(false);
  const messagesLoading = signal(false);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const unreadByAgent = signal<Map<AgentId, number>>(new Map());
  const pending = signal<PermissionRequest[]>([]);
  const answeringId = signal<string | null>(null);
  const answerError = signal<string | null>(null);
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
    toggleSwitcher: () => switcherOpen.set(!switcherOpen()),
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

  return (
    <View testID="workspace-root" class="flex-1 flex-row bg-background">
      <AgentsSidebar
        projectName={props.project.name}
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
        onBack={props.onBack}
        onSelectFeed={() => clearAndSelect({ type: "feed" })}
        onSelectTasks={() => clearAndSelect({ type: "tasks" })}
        onSelectMessages={() => clearAndSelect({ type: "messages" })}
        onSelectSettings={() => clearAndSelect({ type: "settings" })}
        onSelect={selectAgent}
      />
      <If
        when={
          error() != null &&
          error() !== "" &&
          selection().type === "agent" &&
          selectedAgent() == null
        }
      >
        <View class="flex-1 items-center justify-center px-6">
          <Text
            testID="workspace-load-error"
            class="text-[13px] text-destructive text-center"
          >
            {error()}
          </Text>
        </View>
      </If>
      <If when={selection().type === "feed"}>
        <FeedScreen
          project={props.project}
          client={props.client}
          coordinator={coordinator()}
          agents={agents() ?? []}
          pending={pending()}
          answeringId={answeringId()}
          answerError={answerError()}
          sending={busy()}
          sendError={error()}
          onSend={(text: string, permissionMode?: PermissionMode) =>
            sendCoordinatorMessage(
              props.client,
              props.project,
              store,
              flags,
              text,
              permissionMode,
            )
          }
          onAnswer={(request, optionId) =>
            answerPermissionRequest(props.client, flags, request, optionId)
          }
          onSelectAgent={selectAgentById}
        />
      </If>
      <If when={selection().type === "tasks"}>
        <TasksScreen
          tasks={tasks()}
          agents={agents() ?? []}
          loading={tasksLoading() || loading()}
          onSelectAssignee={selectAgentById}
        />
      </If>
      <If when={selection().type === "messages"}>
        <MessagesScreen
          messages={messages()}
          agents={agents() ?? []}
          loading={messagesLoading() || loading()}
        />
      </If>
      <If when={selection().type === "settings"}>
        <ProjectAgentsSettings client={props.client} project={props.project} />
      </If>
      <If when={selection().type === "agent" && selectedAgent() != null}>
        <AgentDetail
          agent={selectedAgent()}
          client={props.client}
          busy={busy()}
          error={error()}
          pending={pending()}
          answeringId={answeringId()}
          answerError={answerError()}
          onPause={(agent) => controlAgent(props.client, flags, agent, "pause")}
          onResume={(agent) =>
            controlAgent(props.client, flags, agent, "resume")
          }
          onStop={(agent) => controlAgent(props.client, flags, agent, "stop")}
          onSend={(agent, text) =>
            sendToAgent(props.client, flags, agent, text)
          }
          onAnswerPermission={(request, optionId) =>
            answerPermissionRequest(props.client, flags, request, optionId)
          }
          onTurnFinished={() => {
            void ensureMessagesLoaded(props.client, props.project, store).then(
              () => syncUnreadFromMessages(store),
            );
          }}
        />
      </If>
      <QuickSwitcher
        open={switcherOpen()}
        agents={agents() ?? []}
        tasks={tasks() ?? []}
        onOpenChange={(open) => switcherOpen.set(open)}
        onSelectScreen={selectScreen}
        onSelectAgent={selectAgent}
        onSelectTask={() => clearAndSelect({ type: "tasks" })}
      />
    </View>
  );
}
