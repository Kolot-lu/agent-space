import { expect, test } from "nsh/test";
import {
  cancelExport,
  exportProjects,
  importArchive,
  inspectArchive,
} from "./archive";
import { exchange, expectDaemonFailure, openedClient } from "./fake-client";
import type { ArchivePreview, ExportReport, ImportReport } from "../generated";

const OPTIONS = {
  include_history: true,
  include_index: false,
  include_attachments: false,
};

const EXPORT_REPORT: ExportReport = {
  path: "/data/out.agentspace",
  size_bytes: 2048,
  projects: [{ id: "p1", name: "shop", rows: [{ file: "tasks.jsonl", rows: 3 }] }],
};

const PREVIEW: ArchivePreview = {
  format_version: 1,
  app_version: "0.1.0",
  exported_at: "2026-12-18T10:00:00Z",
  source: { device_name: "laptop", os: "macos" },
  options: OPTIONS,
  size_bytes: 4096,
  projects: [],
};

const IMPORT_REPORT: ImportReport = {
  projects: [],
  index_queued: [],
};

test("exportProjects sends the selection and returns the report", async () => {
  const { client, socket } = await openedClient();
  const pending = exportProjects(client, {
    projects: ["p1"],
    options: OPTIONS,
    path: "/data/out.agentspace",
  });
  expect(
    await exchange(socket, pending, {
      status: "success",
      output: { type: "export_report", report: EXPORT_REPORT },
    }),
  ).toEqual({
    type: "export_projects",
    projects: ["p1"],
    options: OPTIONS,
    path: "/data/out.agentspace",
  });
  await expect(pending).resolves.toEqual(EXPORT_REPORT);
});

test("cancelExport, inspectArchive and importArchive map their outputs", async () => {
  const { client, socket } = await openedClient();

  const cancel = cancelExport(client);
  expect(
    await exchange(socket, cancel, {
      status: "success",
      output: { type: "done" },
    }),
  ).toEqual({ type: "cancel_export" });

  const inspect = inspectArchive(client, "/data/in.agentspace");
  expect(
    await exchange(socket, inspect, {
      status: "success",
      output: { type: "archive_preview", preview: PREVIEW },
    }),
  ).toEqual({ type: "inspect_archive", path: "/data/in.agentspace" });
  await expect(inspect).resolves.toEqual(PREVIEW);

  const choices = [{ project: "p1", mode: "copy" as const, repos: [] }];
  const imported = importArchive(client, "/data/in.agentspace", choices);
  expect(
    await exchange(socket, imported, {
      status: "success",
      output: { type: "import_report", report: IMPORT_REPORT },
    }),
  ).toEqual({ type: "import_archive", path: "/data/in.agentspace", choices });
  await expect(imported).resolves.toEqual(IMPORT_REPORT);
});

test("daemon refusals surface as errors", async () => {
  const { client, socket } = await openedClient();
  await expectDaemonFailure(
    socket,
    inspectArchive(client, "/data/bad.agentspace"),
    "checksum mismatch in projects/p1/tasks.jsonl",
    "bad_request",
  );
});
