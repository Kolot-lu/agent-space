import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import {
  DEFAULT_TAIL_EVENTS_LIMIT,
  createDaemonClient,
} from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { AgentEvent, ClientMessage, Event, ServerMessage } from "../src/generated";
import { ActivityStream, SAMPLE_AGENTS } from "../src/features/workspace";
import { Button } from "../src/ui";

const COORD = SAMPLE_AGENTS.find((agent) => agent.kind === "coordinator")!;
const SECOND_USER = "second-user-turn";
const SECOND_REPLY = "second-turn-reply";

function buildLongHistory(): AgentEvent[] {
  const total = DEFAULT_TAIL_EVENTS_LIMIT + 20;
  const events: AgentEvent[] = [];
  for (let seq = 1; seq <= total; seq += 1) {
    const isUser = seq === total - 1;
    const isReply = seq === total;
    events.push({
      agent_id: COORD.id,
      seq,
      at: seq,
      kind: isUser
        ? { type: "user_message", text: SECOND_USER }
        : isReply
          ? { type: "assistant_text", text: SECOND_REPLY }
          : { type: "assistant_text", text: `chunk-${seq}` },
    });
  }
  return events;
}

/**
 * ActivityStream with a history longer than one `tail_events` page.
 * Remount forces a history reload after live events arrive.
 */
function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const mounted = signal(true);
  const history = signal<AgentEvent[]>(buildLongHistory());

  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });

  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    void handleClientMessage(data);
  };

  async function handleClientMessage(raw: string): Promise<void> {
    let message: ClientMessage;
    try {
      message = JSON.parse(raw) as ClientMessage;
    } catch {
      return;
    }
    if (message.type === "hello") {
      reply({
        type: "welcome",
        protocol_version: PROTOCOL_VERSION,
        daemon_version: "0.0.0-test",
      });
      queueMicrotask(() => ready.set(true));
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    if (command.type === "tail_events") {
      const events = history()
        .filter((event) => event.agent_id === command.agent && event.seq > command.after_seq)
        .slice(0, command.limit);
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "agent_events", events },
        },
      });
    }
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function pushEvent(event: Event): void {
    reply({ type: "event", event });
  }

  function pushLiveSecondTurn(): void {
    const nextSeq = history().length + 1;
    const user: AgentEvent = {
      agent_id: COORD.id,
      seq: nextSeq,
      at: nextSeq,
      kind: { type: "user_message", text: "live-follow-up" },
    };
    const finished: AgentEvent = {
      agent_id: COORD.id,
      seq: nextSeq + 1,
      at: nextSeq + 1,
      kind: { type: "turn_finished", stop_reason: "end_turn" },
    };
    history.set([...history(), user, finished]);
    pushEvent({ type: "agent_event_appended", event: user });
    pushEvent({ type: "agent_event_appended", event: finished });
  }

  function remountStream(): void {
    mounted.set(false);
    queueMicrotask(() => mounted.set(true));
  }

  client.start();

  return (
    <View class="flex-1">
      <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border flex-none flex-wrap">
        <Button
          label="Live second"
          size="sm"
          testID="history-push-live"
          onPress={pushLiveSecondTurn}
        />
        <Button
          label="Remount"
          size="sm"
          testID="history-remount"
          onPress={remountStream}
        />
        <Text testID="history-harness-ready" class="text-[11px] text-muted-foreground">
          {ready() ? "ready" : "…"}
        </Text>
      </View>
      <If when={ready() && mounted()}>
        <View class="flex-1 min-h-0">
          <ActivityStream agentId={COORD.id} client={client} />
        </View>
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
