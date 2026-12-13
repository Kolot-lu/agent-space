import { Text, View, cleanup, effect, signal, untracked } from "nsh";
import {
  answerPermission,
  isNotImplementedError,
  listAgents,
  listMessages,
  listPendingPermissions,
  pauseAgent,
  resumeAgent,
  sendInput,
  sendToCoordinator,
  stopAgent,
  type DaemonClient,
} from "../../api";
import { DaemonError } from "../../api/errors";
import type {
  Agent,
  AgentId,
  PermissionRequest,
  Project,
} from "../../generated";
import { createPendingPermissionsStore } from "../permissions";
import { AgentDetail } from "./agent-detail";
import {
  AgentsSidebar,
  type WorkspaceSelection,
} from "./agents-sidebar";
import { FeedScreen } from "./feed";
import { sortAgents } from "./sort-agents";
import { unreadCountsByAgent } from "./unread";
import { applyWorkspaceEvent, upsertAgent } from "./workspace-events";

export type WorkspaceScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly onBack?: () => void;
};

/**
 * Project workspace: Feed, agents sidebar, agent detail, permissions inbox.
 */
export function WorkspaceScreen(props: WorkspaceScreenProps) {
  const agents = signal<Agent[] | null>(null);
  const selection = signal<WorkspaceSelection>({ type: "feed" });
  const loading = signal(true);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const unreadByAgent = signal<Map<AgentId, number>>(new Map());
  const pending = signal<PermissionRequest[]>([]);
  const listPermissionsAvailable = signal(true);
  const answeringId = signal<string | null>(null);
  const answerError = signal<string | null>(null);

  const pendingStore = createPendingPermissionsStore(
    () => pending(),
    (next) => pending.set(next),
  );

  async function refreshMessages(): Promise<void> {
    try {
      const list = await listMessages(props.client, props.project.id);
      unreadByAgent.set(unreadCountsByAgent(list));
    } catch (err) {
      if (isNotImplementedError(err)) {
        unreadByAgent.set(new Map());
      }
    }
  }

  async function refreshPermissions(): Promise<void> {
    if (!untracked(() => listPermissionsAvailable())) {
      return;
    }
    try {
      const list = await listPendingPermissions(
        props.client,
        props.project.id,
      );
      pendingStore.setAll(list);
      listPermissionsAvailable.set(true);
    } catch (err) {
      if (isNotImplementedError(err)) {
        listPermissionsAvailable.set(false);
      }
    }
  }

  async function refresh(): Promise<void> {
    loading.set(true);
    error.set(null);
    try {
      const list = sortAgents(await listAgents(props.client, props.project.id));
      agents.set(list);
      const current = untracked(() => selection());
      if (current.type === "agent" && !list.some((a) => a.id === current.id)) {
        selection.set({ type: "feed" });
      }
      await refreshMessages();
      await refreshPermissions();
    } catch (err) {
      agents.set(null);
      error.set(formatError(err));
    } finally {
      loading.set(false);
    }
  }

  effect(() => {
    void refresh();
  });

  effect(() => {
    const unsubscribe = props.client.subscribe((event) => {
      applyWorkspaceEvent(
        event,
        agents,
        selection,
        props.project.id,
        pendingStore,
        () => {
          void refreshMessages();
        },
        () => {
          if (untracked(() => listPermissionsAvailable())) {
            void refreshPermissions();
          }
        },
      );
    });
    cleanup(unsubscribe);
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

  async function withBusy(fn: () => Promise<void>): Promise<void> {
    busy.set(true);
    error.set(null);
    try {
      await fn();
    } catch (err) {
      error.set(formatError(err));
      throw err;
    } finally {
      busy.set(false);
    }
  }

  async function onPause(agent: Agent): Promise<void> {
    await withBusy(async () => {
      upsertAgent(agents, await pauseAgent(props.client, agent.id));
    });
  }

  async function onResume(agent: Agent): Promise<void> {
    await withBusy(async () => {
      upsertAgent(agents, await resumeAgent(props.client, agent.id));
    });
  }

  async function onStop(agent: Agent): Promise<void> {
    await withBusy(async () => {
      upsertAgent(agents, await stopAgent(props.client, agent.id));
    });
  }

  async function onSend(agent: Agent, text: string): Promise<void> {
    await withBusy(async () => {
      await sendInput(props.client, agent.id, text);
    });
  }

  async function onSendToCoordinator(text: string): Promise<void> {
    await withBusy(async () => {
      await sendToCoordinator(props.client, props.project.id, text);
      await refresh();
    });
  }

  async function onAnswer(
    request: PermissionRequest,
    optionId: string,
  ): Promise<void> {
    answeringId.set(request.id);
    answerError.set(null);
    try {
      await answerPermission(props.client, request.id, optionId);
    } catch (err) {
      answerError.set(formatError(err));
      throw err;
    } finally {
      answeringId.set(null);
    }
  }

  function selectAgent(agent: Agent): void {
    error.set(null);
    if (agent.kind === "coordinator") {
      selection.set({ type: "feed" });
      return;
    }
    selection.set({ type: "agent", id: agent.id });
  }

  return (
    <View testID="workspace-root" class="flex-1 flex-row bg-background">
      <AgentsSidebar
        projectName={props.project.name}
        agents={agents()}
        selection={selection()}
        unreadByAgent={unreadByAgent}
        pendingCount={pending().length}
        loading={loading()}
        onBack={props.onBack}
        onSelectFeed={() => {
          error.set(null);
          selection.set({ type: "feed" });
        }}
        onSelect={selectAgent}
      />
      <If
        when={
          error() != null &&
          error() !== "" &&
          selection().type !== "feed" &&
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
          onSend={onSendToCoordinator}
          onAnswer={onAnswer}
          onSelectAgent={(agentId) => {
            const agent = agents()?.find((a) => a.id === agentId);
            if (agent != null) {
              selectAgent(agent);
            }
          }}
        />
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
          onPause={onPause}
          onResume={onResume}
          onStop={onStop}
          onSend={onSend}
          onAnswerPermission={onAnswer}
          onTurnFinished={() => {
            void refreshMessages();
          }}
        />
      </If>
    </View>
  );
}

function formatError(err: unknown): string {
  if (err instanceof DaemonError) {
    return err.message;
  }
  if (err instanceof Error) {
    return err.message;
  }
  return String(err);
}
