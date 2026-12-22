import type {
  ArchivePreview,
  ExportReport,
  ImportReport,
} from "../../../generated";

export const SHOP_ID = "11111111-1111-4111-8111-111111111111";
export const LANDING_ID = "22222222-2222-4222-8222-222222222222";

export const ARCHIVE_PATH = "/data/agentspace-2026-12-18.agentspace";

const NO_OPTIONS = {
  include_history: false,
  include_index: false,
  include_attachments: false,
};

/** Two projects: one already on this computer with a found repo, one new with a missing repo. */
export function sampleArchivePreview(): ArchivePreview {
  return {
    format_version: 1,
    app_version: "0.7.4",
    exported_at: "2026-12-18T09:30:00Z",
    source: { device_name: "Work laptop", os: "macos" },
    options: NO_OPTIONS,
    size_bytes: 14 * 1024 * 1024,
    projects: [
      {
        id: SHOP_ID,
        name: "shop-api",
        counts: [
          { file: "tasks.jsonl", rows: 102 },
          { file: "rules.jsonl", rows: 31 },
        ],
        id_conflict: true,
        name_conflict: false,
        repos: [
          {
            name: "api",
            remote: "git@example.com:shop/api.git",
            original_path: "/code/shop-api",
            missing: false,
          },
        ],
        secrets_referenced: ["STRIPE_TEST_KEY", "DATABASE_URL"],
        secrets_missing: ["STRIPE_TEST_KEY", "DATABASE_URL"],
        upgrades: [],
      },
      {
        id: LANDING_ID,
        name: "landing",
        counts: [
          { file: "tasks.jsonl", rows: 38 },
          { file: "rules.jsonl", rows: 7 },
        ],
        id_conflict: false,
        name_conflict: false,
        repos: [
          {
            name: "site",
            remote: "git@example.com:shop/landing.git",
            original_path: "/code/landing",
            missing: true,
          },
        ],
        secrets_referenced: ["VERCEL_TOKEN"],
        secrets_missing: ["VERCEL_TOKEN"],
        upgrades: [],
      },
    ],
  };
}

export function sampleExportReport(): ExportReport {
  return {
    path: "/data/Desktop/agentspace-2026-12-18.agentspace",
    size_bytes: 14 * 1024 * 1024,
    projects: [
      { id: SHOP_ID, name: "shop-api", rows: [{ file: "tasks.jsonl", rows: 102 }] },
      { id: LANDING_ID, name: "landing", rows: [{ file: "tasks.jsonl", rows: 38 }] },
    ],
  };
}

/** One project imported with a missing secret, one refused because agents are running. */
export function sampleImportReport(failed: boolean): ImportReport {
  return {
    backup: "kas-20261218-101500-before-restore-v9.db",
    index_queued: [LANDING_ID],
    projects: [
      {
        source: LANDING_ID,
        name: "landing",
        mode: "copy",
        outcome: {
          type: "imported",
          project: LANDING_ID,
          inserted: [
            { file: "tasks.jsonl", rows: 38 },
            { file: "rules.jsonl", rows: 7 },
          ],
          kept: [],
        },
        repos: [{ name: "site", outcome: { type: "cloned", path: "/code/landing" } }],
        secrets_missing: ["VERCEL_TOKEN"],
        warnings: [],
      },
      {
        source: SHOP_ID,
        name: "shop-api",
        mode: failed ? "replace" : "merge",
        outcome: failed
          ? {
              type: "failed",
              message: "pause or stop the project's agents before replacing it",
            }
          : {
              type: "imported",
              project: SHOP_ID,
              inserted: [{ file: "tasks.jsonl", rows: 4 }],
              kept: [{ file: "tasks.jsonl", rows: 98 }],
            },
        repos: [],
        secrets_missing: [],
        warnings: [],
      },
    ],
  };
}
