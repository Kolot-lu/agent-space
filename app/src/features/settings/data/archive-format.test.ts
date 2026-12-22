import { expect, test } from "nsh/test";
import type { ArchivePreview, ProjectPreview } from "../../../generated";
import {
  baseName,
  defaultArchiveName,
  dryRunSummary,
  exportPercent,
  folderOf,
  joinPath,
  modeHint,
  withArchiveExtension,
} from "./archive-format";

function project(id: string, name: string, conflict: boolean): ProjectPreview {
  return {
    id,
    name,
    counts: [
      { file: "tasks.jsonl", rows: 140 },
      { file: "rules.jsonl", rows: 38 },
    ],
    id_conflict: conflict,
    name_conflict: false,
    repos: [],
    secrets_referenced: [],
    secrets_missing: [],
    upgrades: [],
  };
}

const PREVIEW: ArchivePreview = {
  format_version: 1,
  app_version: "0.1.0",
  exported_at: "2026-12-18T10:00:00Z",
  source: { device_name: "laptop", os: "macos" },
  options: { include_history: false, include_index: false, include_attachments: false },
  size_bytes: 1,
  projects: [project("a", "shop-api", true), project("b", "landing", false)],
};

test("paths join with the separator the folder uses", () => {
  expect(joinPath("/home/me/Desktop", "x.agentspace")).toBe("/home/me/Desktop/x.agentspace");
  expect(joinPath("/home/me/", "x.agentspace")).toBe("/home/me/x.agentspace");
  expect(joinPath("C:\\Users\\me", "x.agentspace")).toBe("C:\\Users\\me\\x.agentspace");
  expect(baseName("/a/b/c.agentspace")).toBe("c.agentspace");
  expect(folderOf("/a/b/c.agentspace")).toBe("/a/b");
});

test("default file name carries the date and the extension", () => {
  expect(defaultArchiveName(new Date(2026, 11, 18))).toBe("agentspace-2026-12-18.agentspace");
  expect(withArchiveExtension("backup")).toBe("backup.agentspace");
  expect(withArchiveExtension("backup.agentspace")).toBe("backup.agentspace");
});

test("export percent grows with projects and entities and never reaches 100", () => {
  expect(exportPercent(1, 2, 0)).toBe(0);
  expect(exportPercent(2, 2, 0)).toBe(50);
  expect(exportPercent(2, 2, 6)).toBe(75);
  expect(exportPercent(2, 2, 100)).toBeLessThan(100);
  expect(exportPercent(1, 0, 3)).toBe(0);
});

test("dry-run summary follows the chosen modes", () => {
  expect(dryRunSummary(PREVIEW, { a: "copy", b: "copy" })).toBe(
    "adds 2 projects, 280 tasks, 76 rules. Nothing on this computer is changed.",
  );
  expect(dryRunSummary(PREVIEW, { a: "merge", b: "copy" })).toContain(
    "merges into shop-api",
  );
  expect(dryRunSummary(PREVIEW, { a: "replace", b: "skip" })).toBe(
    "replaces shop-api · your current data is backed up first.",
  );
  expect(dryRunSummary(PREVIEW, { a: "skip", b: "skip" })).toBe("nothing will be imported.");
  expect(modeHint("shop-api", "replace")).toContain("backed up");
});
