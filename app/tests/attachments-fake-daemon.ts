import { PROTOCOL_VERSION } from "../src/api/constants";
import type { FakeWebSocket } from "../src/api/fake-socket";
import type {
  AgentEvent,
  AttachmentDto,
  ClientMessage,
  Command,
  CommandOutput,
  ServerMessage,
} from "../src/generated";

/** Checkout 422 mock used as thumbnail and lightbox content in tests. */
export const PNG_CHECKOUT =
  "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";

export const IMAGE_ATT: AttachmentDto = {
  id: "11111111-aaaa-4111-8111-aaaaaaaaaaa1",
  name: "checkout-422.png",
  mime: "image/png",
  kind: "image",
  size: 245_760,
  created_at: 1_700_000_100_000,
};

export const FILE_ATT: AttachmentDto = {
  id: "11111111-aaaa-4111-8111-aaaaaaaaaaa2",
  name: "error.log",
  mime: "text/plain",
  kind: "text",
  size: 14_336,
  created_at: 1_700_000_100_000,
};

export type AttachmentsFakeOptions = {
  readonly socket: FakeWebSocket;
  readonly agentId: string;
  readonly events: AgentEvent[];
  readonly failUpload?: boolean;
  readonly onReady?: () => void;
  readonly commands?: Command[];
};

/**
 * Fake `/ui` daemon for attachment composer, transcript, and screenshots.
 */
export function bindAttachmentsFakeDaemon(options: AttachmentsFakeOptions): void {
  const stored = new Map<string, AttachmentDto>([
    [IMAGE_ATT.id, IMAGE_ATT],
    [FILE_ATT.id, FILE_ATT],
  ]);
  let nextId = 3;
  const originalSend = options.socket.send.bind(options.socket);
  options.socket.send = (data: string) => {
    originalSend(data);
    void handle(data);
  };

  async function handle(raw: string): Promise<void> {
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
      queueMicrotask(() => options.onReady?.());
      return;
    }
    if (message.type !== "request") {
      return;
    }
    options.commands?.push(message.command);
    answer(message.id, message.command);
  }

  function answer(id: number, command: Command): void {
    if (command.type === "list_agents") {
      ok(id, { type: "agents", agents: [] });
      return;
    }
    if (command.type === "list_pending_permissions") {
      ok(id, { type: "permissions", requests: [] });
      return;
    }
    if (command.type === "list_models") {
      ok(id, {
        type: "models",
        provider: command.provider,
        models: [],
        source: "fallback",
      });
      return;
    }
    if (command.type === "tail_events") {
      const events = options.events
        .filter((e) => e.agent_id === command.agent && e.seq > command.after_seq)
        .slice(0, command.limit);
      ok(id, { type: "agent_events", events });
      return;
    }
    if (command.type === "add_attachment" || command.type === "add_attachment_from_path") {
      if (options.failUpload === true) {
        fail(id, "File is too large (21 MB). The limit is 20 MB.");
        return;
      }
      const name =
        command.type === "add_attachment"
          ? command.name
          : (command.path.split("/").pop() ?? "file");
      const image = /\.(png|jpe?g|gif|webp)$/i.test(name);
      const dto: AttachmentDto = {
        id: `11111111-aaaa-4111-8111-aaaaaaaaaa${String(nextId).padStart(2, "0")}`,
        name,
        mime: image ? "image/png" : "text/plain",
        kind: image ? "image" : "text",
        size: name === "checkout-422.png" ? 245_760 : image ? 12_288 : 14_336,
        created_at: Date.now(),
      };
      nextId += 1;
      stored.set(dto.id, dto);
      ok(id, { type: "attachment", attachment: dto });
      return;
    }
    if (command.type === "get_attachments") {
      ok(id, {
        type: "attachments",
        attachments: command.ids
          .map((attId) => stored.get(attId))
          .filter((item): item is AttachmentDto => item != null),
      });
      return;
    }
    if (command.type === "get_attachment_content") {
      ok(id, {
        type: "attachment_content",
        mime: "image/png",
        data_base64: PNG_CHECKOUT,
      });
      return;
    }
    if (
      command.type === "send_input" ||
      command.type === "pause_agent" ||
      command.type === "list_limits"
    ) {
      if (command.type === "list_limits") {
        ok(id, { type: "limits", limits: [] });
        return;
      }
      ok(id, { type: "done" });
    }
  }

  function ok(id: number, output: CommandOutput): void {
    reply({
      type: "response",
      id,
      outcome: { status: "success", output },
    });
  }

  function fail(id: number, message: string): void {
    reply({
      type: "response",
      id,
      outcome: {
        status: "failure",
        error: { code: "bad_request", message },
      },
    });
  }

  function reply(message: ServerMessage): void {
    queueMicrotask(() => options.socket.simulateMessage(JSON.stringify(message)));
  }
}
