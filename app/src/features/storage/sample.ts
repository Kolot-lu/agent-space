import type {
  AgentId,
  ProjectId,
  StorageClass,
  StorageItem,
  StorageItemKind,
  StorageReport,
} from "../../generated";

export const SAMPLE_STORAGE_PROJECT_ID: ProjectId =
  "11111111-1111-4111-8111-111111111111";

export const SAMPLE_AGENT_TESTS: AgentId = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1";
export const SAMPLE_AGENT_BACKEND: AgentId =
  "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb2";
export const SAMPLE_AGENT_FRONTEND: AgentId =
  "cccccccc-cccc-4ccc-8ccc-ccccccccccc3";

const GB = 1024 * 1024 * 1024;
const NOW = Date.parse("2026-12-20T12:00:00Z");

export function sampleStorageItem(
  overrides: Partial<StorageItem> & {
    readonly class?: StorageClass;
    readonly kind?: StorageItemKind;
  } = {},
): StorageItem {
  return {
    id: "item-1",
    project_id: SAMPLE_STORAGE_PROJECT_ID,
    kind: "worktree",
    rel_path: "worktrees/tests/catalog-fixtures",
    bytes: 2 * GB,
    class: { type: "free" },
    modified_at: NOW,
    children: [],
    ...overrides,
  };
}

/**
 * Neutral Storage report for tests and screenshots.
 */
export function sampleStorageReport(
  overrides: Partial<StorageReport> = {},
): StorageReport {
  const cache = sampleStorageItem({
    id: "w1c",
    kind: "cache",
    rel_path: "worktrees/tests/catalog-fixtures/target",
    bytes: 6.2 * GB,
    class: { type: "free" },
    agent: SAMPLE_AGENT_TESTS,
    modified_at: NOW - 2 * 86_400_000,
  });
  const items: StorageItem[] = [
    sampleStorageItem({
      id: "w1",
      rel_path: "worktrees/tests/catalog-fixtures",
      bytes: 8.2 * GB,
      class: { type: "keep", reason: "unmerged" },
      agent: SAMPLE_AGENT_TESTS,
      modified_at: NOW - 2 * 86_400_000,
      children: [cache],
    }),
    sampleStorageItem({
      id: "w2",
      rel_path: "worktrees/backend/orders-refund",
      bytes: 3.1 * GB,
      class: { type: "keep", reason: "in_use" },
      agent: SAMPLE_AGENT_BACKEND,
      modified_at: NOW - 5 * 60_000,
    }),
    sampleStorageItem({
      id: "w3",
      rel_path: "worktrees/backend/api-old",
      bytes: 2.4 * GB,
      class: { type: "keep", reason: "uncommitted" },
      agent: SAMPLE_AGENT_BACKEND,
      approval_requested_by: SAMPLE_AGENT_BACKEND,
      modified_at: NOW - 6 * 86_400_000,
    }),
    sampleStorageItem({
      id: "c1",
      kind: "cache",
      rel_path: "caches/frontend/t-07/node_modules",
      bytes: 1.8 * GB,
      class: { type: "free" },
      agent: SAMPLE_AGENT_FRONTEND,
      modified_at: NOW - 9 * 86_400_000,
    }),
    sampleStorageItem({
      id: "w4",
      rel_path: "worktrees/frontend/t-11-cart",
      bytes: 0.7 * GB,
      class: { type: "auto", since: NOW - 19 * 3_600_000 },
      agent: SAMPLE_AGENT_FRONTEND,
      modified_at: NOW - 19 * 3_600_000,
    }),
    sampleStorageItem({
      id: "t1",
      kind: "temp",
      rel_path: "tmp/tests/run-1214",
      bytes: 0.6 * GB,
      class: { type: "free" },
      agent: SAMPLE_AGENT_TESTS,
      modified_at: NOW - 4 * 86_400_000,
    }),
    sampleStorageItem({
      id: "w5",
      rel_path: "worktrees/backend/t-09-schema",
      bytes: 0.5 * GB,
      class: { type: "auto", since: NOW - 5 * 3_600_000 },
      agent: SAMPLE_AGENT_BACKEND,
      modified_at: NOW - 5 * 3_600_000,
    }),
    sampleStorageItem({
      id: "a1",
      kind: "artifact",
      rel_path: "artifacts/backend/build-logs-1209",
      bytes: 0.5 * GB,
      class: { type: "free" },
      agent: SAMPLE_AGENT_BACKEND,
      modified_at: NOW - 11 * 86_400_000,
    }),
    sampleStorageItem({
      id: "t2",
      kind: "temp",
      rel_path: "tmp/frontend/e2e-run",
      bytes: 0.3 * GB,
      class: { type: "keep", reason: "in_use" },
      agent: SAMPLE_AGENT_FRONTEND,
      modified_at: NOW,
    }),
    sampleStorageItem({
      id: "a2",
      kind: "artifact",
      rel_path: "artifacts/tests/e2e-videos-1218",
      bytes: 0.3 * GB,
      class: { type: "keep", reason: "recent" },
      agent: SAMPLE_AGENT_TESTS,
      approval_requested_by: SAMPLE_AGENT_TESTS,
      modified_at: NOW - 2 * 86_400_000,
    }),
  ];
  const report: StorageReport = {
    project_id: SAMPLE_STORAGE_PROJECT_ID,
    root: "/tmp/shop-api/.kas",
    total_bytes: sumBytes(items),
    free_bytes: classBytes(items, "free"),
    auto_bytes: classBytes(items, "auto"),
    keep_bytes: classBytes(items, "keep"),
    items,
    scanned_at: NOW - 4 * 60_000,
    volume_free_bytes: 61 * GB,
    volume_total_bytes: 460 * GB,
    scanning: false,
    disk: { level: "ok", free_percent: 13, needed_bytes: 0 },
  };
  return { ...report, ...overrides };
}

export function emptyStorageReport(
  overrides: Partial<StorageReport> = {},
): StorageReport {
  return sampleStorageReport({
    total_bytes: 0,
    free_bytes: 0,
    auto_bytes: 0,
    keep_bytes: 0,
    items: [],
    scanning: false,
    ...overrides,
  });
}

export function scanningStorageReport(
  overrides: Partial<StorageReport> = {},
): StorageReport {
  return sampleStorageReport({
    items: [],
    total_bytes: 0,
    free_bytes: 0,
    auto_bytes: 0,
    keep_bytes: 0,
    scanning: true,
    ...overrides,
  });
}

function sumBytes(items: readonly StorageItem[]): number {
  return items.reduce((sum, item) => sum + item.bytes, 0);
}

function classBytes(
  items: readonly StorageItem[],
  kind: StorageClass["type"],
): number {
  return items.reduce((sum, item) => {
    const self = item.class.type === kind ? item.bytes - childBytes(item) : 0;
    const nested = item.children.reduce(
      (inner, child) =>
        inner + (child.class.type === kind ? child.bytes : 0),
      0,
    );
    return sum + self + nested;
  }, 0);
}

function childBytes(item: StorageItem): number {
  return item.children.reduce((sum, child) => sum + child.bytes, 0);
}