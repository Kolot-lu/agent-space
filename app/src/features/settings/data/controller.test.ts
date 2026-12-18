import { expect, test } from "nsh/test";
import { PROTOCOL_VERSION } from "../../../api/constants";
import { createDaemonClient } from "../../../api";
import { FakeWebSocket } from "../../../api/fake-socket";
import { wait } from "../../../api/fake-client";
import type { BackupList, ClientMessage, ServerMessage } from "../../../generated";
import { createDataSettingsController } from "./controller";

const LIST: BackupList = {
  items: [
    {
      name: "kas-20261218-090000-daily-v9.db",
      reason: "daily",
      created_at: Math.floor(Date.parse("2026-12-18T09:00:00") / 1000),
      size_bytes: 48_000_000,
      schema_version: 9,
      compatible: true,
    },
    {
      name: "kas-20261214-103000-before-migration-v10.db",
      reason: "before_migration",
      created_at: Math.floor(Date.parse("2026-12-14T10:30:00") / 1000),
      size_bytes: 47_000_000,
      schema_version: 10,
      compatible: false,
    },
  ],
  data_dir: "~/Library/Application Support/lu.kolot.kas",
  db_size_bytes: 48_000_000,
  keep_daily: 7,
};

async function harness(handlers: {
  readonly onList?: () => BackupList;
  readonly onCreate?: () => BackupList["items"][0];
  readonly onRestore?: (
    name: string,
  ) =>
    | { ok: true }
    | { ok: false; message: string };
  readonly onKeep?: (keep: number) => number;
}): Promise<{
  controller: ReturnType<typeof createDataSettingsController>;
  reconnects: () => number;
}> {
  const socket = new FakeWebSocket({ autoOpen: true });
  let reconnects = 0;
  const client = createDaemonClient({
    token: "secret",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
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
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    if (command.type === "list_backups") {
      replyOk(id, {
        type: "backup_list",
        list: handlers.onList?.() ?? LIST,
      });
      return;
    }
    if (command.type === "create_backup") {
      const backup =
        handlers.onCreate?.() ?? {
          name: "kas-20261218-132500-manual-v9.db",
          reason: "manual" as const,
          created_at: Math.floor(Date.now() / 1000),
          size_bytes: 48_000_000,
          schema_version: 9,
          compatible: true,
        };
      replyOk(id, { type: "backup_info", backup });
      return;
    }
    if (command.type === "restore_backup") {
      const result = handlers.onRestore?.(command.name) ?? { ok: true as const };
      if (!result.ok) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "bad_request", message: result.message },
          },
        });
        return;
      }
      replyOk(id, {
        type: "restore_outcome",
        outcome: { restart_required: true },
      });
      return;
    }
    if (command.type === "set_backup_keep_daily") {
      replyOk(id, {
        type: "backup_keep_daily",
        keep: handlers.onKeep?.(command.keep) ?? command.keep,
      });
    }
  }

  function reply(message: ServerMessage): void {
    socket.simulateMessage(JSON.stringify(message));
  }

  function replyOk(id: number, output: object): void {
    reply({
      type: "response",
      id,
      outcome: { status: "success", output: output as never },
    });
  }

  client.start();
  await wait(30);
  const controller = createDataSettingsController({
    getClient: () => client,
    reconnectDaemon: () => {
      reconnects += 1;
    },
    nowMs: () => Date.parse("2026-12-18T15:00:00"),
  });
  return { controller, reconnects: () => reconnects };
}

test("reload lists backups and keep-daily commits", async () => {
  const { controller } = await harness({});
  await controller.reload();
  expect(controller.list()?.items.length).toBe(2);
  expect(controller.keepDraft()).toBe("7");
  controller.setKeepDraft("14");
  await controller.commitKeepDaily();
  expect(controller.list()?.keep_daily).toBe(14);
  controller.setKeepDraft("0");
  expect(controller.keepFieldError()).toContain("1 to 60");
  controller.dispose();
});

test("back up now highlights the new row", async () => {
  const { controller } = await harness({});
  await controller.reload();
  await controller.backUpNow();
  expect(controller.highlightedName()).toBe(
    "kas-20261218-132500-manual-v9.db",
  );
  expect(controller.list()?.items[0]?.reason).toBe("manual");
  controller.dispose();
});

test("restore confirm → restarting → reconnected; blocked refusal", async () => {
  let refuse = false;
  const { controller, reconnects } = await harness({
    onRestore: () =>
      refuse
        ? {
            ok: false,
            message: "Pause or stop all agents before restoring.",
          }
        : { ok: true },
  });
  await controller.reload();
  const name = LIST.items[0]!.name;
  controller.askRestore(name);
  expect(controller.confirmName()).toBe(name);
  await controller.confirmRestore();
  expect(reconnects()).toBe(1);
  expect(controller.reconnected()).toContain("Today 09:00");
  expect(controller.restarting()).toBe(false);

  refuse = true;
  controller.askRestore(name);
  await controller.confirmRestore();
  expect(controller.blocked()?.message).toContain("Pause or stop");
  controller.dispose();
});
