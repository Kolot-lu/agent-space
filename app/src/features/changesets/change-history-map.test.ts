import { expect, test } from "nsh/test";
import type { ChangeItemDto, ChangesetDto } from "../../generated";
import { SAMPLE_AGENTS } from "../workspace/sample-agents";
import {
  formatChangeWhen,
  historyStatus,
  mapChangeHistory,
  newestFirst,
} from "./change-history-map";
import {
  CHANGESET_PROJECT,
  HISTORY_COORDINATOR,
  HISTORY_NOW_MS,
  HISTORY_OLDER_MS,
  HISTORY_TODAY_MS,
  HISTORY_WORKER_AGENT,
} from "./changeset-fixtures";

test("author labels cover every author kind", () => {
  expect(
    mapChangeHistory(sheet({ type: "user" }), SAMPLE_AGENTS, HISTORY_NOW_MS)
      .authorLabel,
  ).toBe("you");
  expect(
    mapChangeHistory(
      sheet({ type: "agent", agent: HISTORY_COORDINATOR }),
      SAMPLE_AGENTS,
      HISTORY_NOW_MS,
    ).authorLabel,
  ).toBe("coordinator");
  expect(
    mapChangeHistory(
      sheet({ type: "agent", agent: HISTORY_WORKER_AGENT }),
      SAMPLE_AGENTS,
      HISTORY_NOW_MS,
    ).authorLabel,
  ).toBe("frontend");
  expect(
    mapChangeHistory(
      sheet({ type: "client", name: "Claude Desktop" }),
      SAMPLE_AGENTS,
      HISTORY_NOW_MS,
    ).authorLabel,
  ).toBe("Claude Desktop");
  expect(
    mapChangeHistory(sheet({ type: "system" }), SAMPLE_AGENTS, HISTORY_NOW_MS)
      .authorLabel,
  ).toBe("system");
});

test("status pill prefers pending, then failed, rejected, undone", () => {
  expect(historyStatus(withStatuses(["pending", "failed"]))).toBe(
    "needs_approval",
  );
  expect(historyStatus(withStatuses(["failed", "applied"]))).toBe("failed");
  expect(historyStatus(withStatuses(["rejected", "rejected"]))).toBe("rejected");
  expect(historyStatus(withStatuses(["undone", "undone"]))).toBe("undone");
  expect(historyStatus(withStatuses(["undone", "rejected"]))).toBe("undone");
  expect(historyStatus(withStatuses(["applied", "undone"]))).toBe("applied");
  expect(historyStatus(withStatuses(["applied"]))).toBe("applied");
});

test("Undo and Review follow item status and undo data", () => {
  const pending = mapChangeHistory(
    withStatuses(["pending"]),
    SAMPLE_AGENTS,
    HISTORY_NOW_MS,
  );
  expect(pending.canReview).toBe(true);
  expect(pending.canUndo).toBe(false);
  const undoable = mapChangeHistory(
    withItems([item("applied", true)]),
    SAMPLE_AGENTS,
    HISTORY_NOW_MS,
  );
  expect(undoable.canUndo).toBe(true);
  expect(undoable.canReview).toBe(false);
  const noUndo = mapChangeHistory(
    withItems([item("applied", false)]),
    SAMPLE_AGENTS,
    HISTORY_NOW_MS,
  );
  expect(noUndo.canUndo).toBe(false);
});

test("time is clock today and month-day otherwise", () => {
  expect(formatChangeWhen(HISTORY_TODAY_MS, HISTORY_NOW_MS)).toBe("14:30");
  expect(formatChangeWhen(HISTORY_OLDER_MS, HISTORY_NOW_MS)).toBe("Dec 9");
});

test("newestFirst orders by created_at descending", () => {
  const older = { ...withStatuses(["applied"]), created_at: 1, id: "old" };
  const newer = { ...withStatuses(["applied"]), created_at: 2, id: "new" };
  expect(newestFirst([older, newer]).map((row) => row.id)).toEqual([
    "new",
    "old",
  ]);
});

function sheet(author: ChangesetDto["author"]): ChangesetDto {
  return {
    ...withStatuses(["applied"]),
    author,
  };
}

function withStatuses(statuses: ChangeItemDto["status"][]): ChangesetDto {
  return withItems(
    statuses.map((status, index) => ({
      ...item(status, status === "applied"),
      index,
    })),
  );
}

function withItems(items: ChangeItemDto[]): ChangesetDto {
  return {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa99",
    project: CHANGESET_PROJECT.id,
    author: { type: "user" },
    reason: "sample change",
    created_at: HISTORY_TODAY_MS,
    items,
  };
}

function item(
  status: ChangeItemDto["status"],
  hasUndo: boolean,
): ChangeItemDto {
  return {
    index: 0,
    kind: { type: "start_indexing" },
    status,
    error: status === "failed" ? "boom" : null,
    has_undo: hasUndo,
  };
}
