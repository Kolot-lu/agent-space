import { expect, test } from "nsh/test";
import { exchange, openedClient, wait } from "../../../api/fake-client";
import type { FakeWebSocket } from "../../../api/fake-socket";
import type { Command, Event, Outcome } from "../../../generated";
import { SAMPLE_PROJECTS } from "../../projects/sample-projects";
import {
  LANDING_ID,
  SHOP_ID,
  sampleArchivePreview,
  sampleExportReport,
  sampleImportReport,
} from "./archive-fixtures";
import { createExportController } from "./export-controller";
import { createImportController } from "./import-controller";

const PROJECTS = SAMPLE_PROJECTS.slice(0, 2);

function success(output: object): Outcome {
  return { status: "success", output: output as never };
}

function failure(message: string): Outcome {
  return { status: "failure", error: { code: "bad_request", message } };
}

function pushEvent(socket: FakeWebSocket, event: Event): void {
  socket.simulateMessage(JSON.stringify({ type: "event", event }));
}

async function exportSetup() {
  const { client, socket } = await openedClient();
  const controller = createExportController({
    getClient: () => client,
    defaultFolder: () => "/data/Desktop",
    now: () => new Date(2026, 11, 18),
    pickFolder: async () => "/data/Documents",
    writeClipboard: async () => undefined,
  });
  const opening = controller.open();
  await exchange(socket, opening, success({ type: "projects", projects: PROJECTS }));
  return { client, socket, controller };
}

test("export sheet opens with every project, the default folder and a dated name", async () => {
  const { controller } = await exportSetup();
  expect(controller.phase()).toBe("choose");
  expect(controller.selected().size).toBe(2);
  expect(controller.fileName()).toBe("agentspace-2026-12-18.agentspace");
  expect(controller.targetPath()).toBe("/data/Desktop/agentspace-2026-12-18.agentspace");
  controller.toggleProject(PROJECTS[0]!.id);
  expect(controller.selected().size).toBe(1);
  controller.toggleAll();
  expect(controller.selected().size).toBe(2);
  controller.toggleAll();
  expect(controller.canExport()).toBe(false);
});

test("export sends the choices, follows progress and ends on the report", async () => {
  const { socket, controller } = await exportSetup();
  controller.toggleProject(PROJECTS[1]!.id);
  controller.includeHistory.set(true);
  await controller.chooseFolder();
  controller.fileName.set("moving");
  const running = controller.start();
  await wait(10);
  expect(controller.phase()).toBe("progress");
  pushEvent(socket, {
    type: "export_progress",
    project: PROJECTS[0]!.id,
    name: "shop-api",
    index: 1,
    total: 1,
    entity: "tasks.jsonl",
    rows: 500,
    bytes: 2048,
  });
  await wait(5);
  expect(controller.progress()?.name).toBe("shop-api");
  expect(controller.progress()?.bytes).toBe(2048);
  const sent = await exchange(
    socket,
    running,
    success({ type: "export_report", report: sampleExportReport() }),
  );
  expect(sent).toEqual({
    type: "export_projects",
    projects: [PROJECTS[0]!.id],
    options: { include_history: true, include_index: false, include_attachments: true },
    path: "/data/Documents/moving.agentspace",
  });
  expect(controller.phase()).toBe("done");
  expect(controller.report()?.projects.length).toBe(2);
  await controller.copyPath();
  expect(controller.copied()).toBe(true);
});

test("a refused export returns to the sheet with the daemon's words", async () => {
  const { socket, controller } = await exportSetup();
  const running = controller.start();
  await exchange(socket, running, failure("/data/Desktop/x.agentspace already exists"));
  expect(controller.phase()).toBe("choose");
  expect(controller.error()).toBe("/data/Desktop/x.agentspace already exists");
});

test("cancel asks the daemon to stop and a cancelled export shows no error", async () => {
  const { socket, controller } = await exportSetup();
  const running = controller.start();
  await wait(10);
  const exportId = JSON.parse(socket.sent[socket.sent.length - 1]!).id as number;
  const cancelling = controller.cancel();
  const cancel = await exchange(socket, cancelling, success({ type: "done" }));
  expect(cancel).toEqual({ type: "cancel_export" } satisfies Command);
  expect(controller.cancelling()).toBe(true);
  socket.simulateMessage(
    JSON.stringify({
      type: "response",
      id: exportId,
      outcome: failure("export cancelled"),
    }),
  );
  await running;
  expect(controller.phase()).toBe("choose");
  expect(controller.error()).toBeNull();
  expect(controller.cancelling()).toBe(false);
});

async function importSetup() {
  const { client, socket } = await openedClient();
  const controller = createImportController({
    getClient: () => client,
    pickFolder: async () => "/code/picked",
    pickFiles: async () => ["/data/in.agentspace"],
  });
  controller.open();
  controller.setPath("/data/in.agentspace");
  const reading = controller.inspect();
  const sent = await exchange(
    socket,
    reading,
    success({ type: "archive_preview", preview: sampleArchivePreview() }),
  );
  expect(sent).toEqual({ type: "inspect_archive", path: "/data/in.agentspace" });
  return { socket, controller };
}

test("inspecting an archive shows the dry run with Copy as the default mode", async () => {
  const { controller } = await importSetup();
  expect(controller.phase()).toBe("review");
  expect(controller.modes()).toEqual({ [SHOP_ID]: "copy", [LANDING_ID]: "copy" });
  expect(controller.importCount()).toBe(2);
});

test("a refused archive stays on the file step with the daemon's message", async () => {
  const { client, socket } = await openedClient();
  const controller = createImportController({ getClient: () => client });
  controller.open();
  controller.setPath("/data/bad.agentspace");
  await exchange(socket, controller.inspect(), failure("checksum mismatch in tasks.jsonl"));
  expect(controller.phase()).toBe("pick");
  expect(controller.error()).toBe("checksum mismatch in tasks.jsonl");
});

test("mode, repo and mismatch choices end up in the import request", async () => {
  const { socket, controller } = await importSetup();
  controller.setMode(SHOP_ID, "replace");
  controller.setMode(LANDING_ID, "copy");
  await controller.chooseRepoFolder(LANDING_ID, "site");
  controller.toggleMismatch(LANDING_ID, "site");
  const running = controller.start();
  await wait(10);
  expect(controller.phase()).toBe("progress");
  pushEvent(socket, { type: "import_progress", done: 1, total: 2 });
  await wait(5);
  expect(controller.progress()).toEqual({ done: 1, total: 2 });
  const sent = await exchange(
    socket,
    running,
    success({ type: "import_report", report: sampleImportReport(false) }),
  );
  expect(sent).toEqual({
    type: "import_archive",
    path: "/data/in.agentspace",
    choices: [
      { project: SHOP_ID, mode: "replace", repos: [] },
      {
        project: LANDING_ID,
        mode: "copy",
        repos: [
          {
            repo: "site",
            choice: { type: "use_folder", path: "/code/picked" },
            confirm_mismatch: true,
          },
        ],
      },
    ],
  });
  expect(controller.phase()).toBe("result");
});

test("cloning picks a folder named after the repo; skipped projects do not run", async () => {
  const { socket, controller } = await importSetup();
  await controller.chooseCloneTarget(LANDING_ID, "site", "git@example.com:shop/landing.git");
  expect(controller.repoDraft(LANDING_ID, "site")).toEqual({
    kind: "clone",
    url: "git@example.com:shop/landing.git",
    into: "/code/picked/site",
  });
  controller.setRepo(LANDING_ID, "site", null);
  expect(controller.repoDraft(LANDING_ID, "site")).toBeUndefined();
  controller.setMode(SHOP_ID, "skip");
  controller.setMode(LANDING_ID, "skip");
  expect(controller.importCount()).toBe(0);
  const before = socket.sent.length;
  await controller.start();
  expect(socket.sent.length).toBe(before);
});

test("a refused import returns to the review with the daemon's words", async () => {
  const { socket, controller } = await importSetup();
  const running = controller.start();
  await exchange(socket, running, failure("this archive was written by a newer app"));
  expect(controller.phase()).toBe("review");
  expect(controller.error()).toBe("this archive was written by a newer app");
});
