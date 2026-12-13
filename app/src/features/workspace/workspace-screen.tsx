import { Text, View, cleanup, effect, signal, untracked } from "nsh";
import {
  isNotImplementedError,
  listAgents,
  listMessages,
  pauseAgent,
  resumeAgent,
  sendInput,
  stopAgent,
  type DaemonClient,
} from "../../api";
import { DaemonError } from "../../api/errors";
import type { Agent, AgentId, Event, Project } from "../../generated";
import { AgentDetail } from "./agent-detail";
import { AgentsSidebar } from "./agents-sidebar";
import { sortAgents } from "./sort-agents";
import { unreadCountsByAgent } from "./unread";

export type WorkspaceScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly onBack?: () => void;
};

/**
 * Project workspace: agents sidebar + agent detail (Pause / Resume / Stop / Send).
 */
export function WorkspaceScreen(props: WorkspaceScreenProps) {
  const agents = signal<Agent[] | null>(null);
  const selectedId = signal<AgentId | null>(null);
  const loading = signal(true);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const unreadByAgent = signal<Map<AgentId, number>>(new Map());

  async function refreshMessages(): Promise<void> {
    try {
      const list = await listMessages(props.client, props.project.id);
      unreadByAgent.set(unreadCountsByAgent(list));
    } catch (err) {
      if (isNotImplementedError(err)) {
        unreadByAgent.set(new Map());
        return;
      }
      // Quiet: unread is secondary; keep last known counts.
    }
  }

  async function refresh(): Promise<void> {
    loading.set(true);
    error.set(null);
    try {
      const list = sortAgents(await listAgents(props.client, props.project.id));
      agents.set(list);
      const current = untracked(() => selectedId());
      if (current == null || !list.some((a) => a.id === current)) {
        selectedId.set(list[0]?.id ?? null);
      }
      await refreshMessages();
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
      applyEvent(event, agents, selectedId, props.project.id, () => {
        void refreshMessages();
      });
    });
    cleanup(unsubscribe);
  });

  function selectedAgent(): Agent | null {
    const id = selectedId();
    if (id == null) {
      return null;
    }
    return agents()?.find((a) => a.id === id) ?? null;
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
      const updated = await pauseAgent(props.client, agent.id);
      upsertAgent(agents, updated);
    });
  }

  async function onResume(agent: Agent): Promise<void> {
    await withBusy(async () => {
      const updated = await resumeAgent(props.client, agent.id);
      upsertAgent(agents, updated);
    });
  }

  async function onStop(agent: Agent): Promise<void> {
    await withBusy(async () => {
      const updated = await stopAgent(props.client, agent.id);
      upsertAgent(agents, updated);
    });
  }

  async function onSend(agent: Agent, text: string): Promise<void> {
    await withBusy(async () => {
      await sendInput(props.client, agent.id, text);
    });
  }

  return (
    <View testID="workspace-root" class="flex-1 flex-row bg-background">
      <AgentsSidebar
        projectName={props.project.name}
        agents={agents()}
        selectedId={selectedId()}
        unreadByAgent={unreadByAgent}
        loading={loading()}
        onBack={props.onBack}
        onSelect={(agent) => {
          error.set(null);
          selectedId.set(agent.id);
        }}
      />
      <If when={error() != null && error() !== "" && selectedAgent() == null}>
        <View class="flex-1 items-center justify-center px-6">
          <Text testID="workspace-load-error" class="text-[13px] text-destructive text-center">
            {error()}
          </Text>
        </View>
      </If>
      <If when={error() == null || error() === "" || selectedAgent() != null}>
        <AgentDetail
          agent={selectedAgent()}
          client={props.client}
          busy={busy()}
          error={error()}
          onPause={onPause}
          onResume={onResume}
          onStop={onStop}
          onSend={onSend}
          onTurnFinished={() => {
            void refreshMessages();
          }}
        />
      </If>
    </View>
  );
}

function upsertAgent(
  agents: ReturnType<typeof signal<Agent[] | null>>,
  updated: Agent,
): void {
  const list = agents() ?? [];
  agents.set(sortAgents([...list.filter((a) => a.id !== updated.id), updated]));
}

function applyEvent(
  event: Event,
  agents: ReturnType<typeof signal<Agent[] | null>>,
  selectedId: ReturnType<typeof signal<AgentId | null>>,
  projectId: Project["id"],
  onMessagesChanged: () => void,
): void {
  if (event.type === "agent_saved") {
    if (event.agent.project_id !== projectId) {
      return;
    }
    upsertAgent(agents, event.agent);
    return;
  }
  if (event.type === "agent_deleted") {
    const list = agents();
    if (list == null) {
      return;
    }
    const next = list.filter((a) => a.id !== event.id);
    agents.set(next);
    if (selectedId() === event.id) {
      selectedId.set(next[0]?.id ?? null);
    }
    return;
  }
  if (event.type === "message_saved") {
    if (event.message.project_id !== projectId) {
      return;
    }
    onMessagesChanged();
  }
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
