import { expect, test } from "nsh/test";
import {
  chipCount,
  hitKey,
  isRecordHit,
  kindLabel,
  MEMORY_CHIPS,
  recordSearchModeLabel,
  visibleMemoryChips,
} from "./record-kinds";
import { authorLabel } from "./record-author";
import {
  emptyAddRecordDraft,
  hasAddRecordErrors,
  parseTags,
  validateAddRecord,
} from "./add-record-form";

test("All chip sums counts and Decisions reads its own", () => {
  const counts = [
    { kind: "decision" as const, count: 2 },
    { kind: "fact" as const, count: 1 },
    { kind: "rule" as const, count: 4 },
    { kind: "symbol" as const, count: 0 },
  ];
  expect(chipCount(MEMORY_CHIPS[0]!, counts)).toBe(7);
  expect(chipCount(MEMORY_CHIPS[1]!, counts)).toBe(2);
  expect(chipCount(MEMORY_CHIPS[5]!, counts)).toBe(0);
});

test("browse hides summary, symbol and plan chips until a query is typed", () => {
  expect(visibleMemoryChips("").map((item) => item.id)).toEqual([
    "all",
    "decision",
    "fact",
    "known_issue",
  ]);
  expect(visibleMemoryChips("idempotency").map((item) => item.id)).toContain(
    "symbol",
  );
});

test("Plan chip is last and labelled Plan", () => {
  const last = MEMORY_CHIPS[MEMORY_CHIPS.length - 1];
  expect(last?.id).toBe("plan");
  expect(last?.label).toBe("Plan");
  expect(kindLabel("plan")).toBe("Plan");
  expect(isRecordHit("plan", null)).toBe(false);
});

test("search_memory mode labels match hybrid and keyword_only", () => {
  expect(recordSearchModeLabel("hybrid")).toBe("Meaning + keyword");
  expect(recordSearchModeLabel("keyword_only")).toBe("Keyword only");
});

test("symbol hits are not records", () => {
  expect(isRecordHit("symbol", null)).toBe(false);
  expect(isRecordHit("decision", "rec-1")).toBe(true);
  expect(hitKey({ kind: "symbol", path: "a.rs", title: "fn a" })).toBe(
    "symbol:a.rs:fn a",
  );
});

test("author labels resolve user and agent names", () => {
  expect(authorLabel({ type: "user" }, [])).toBe("You");
  expect(
    authorLabel({ type: "agent", id: "a1" }, [
      {
        id: "a1",
        project_id: "p",
        name: "coordinator",
        role: "coordinator",
        kind: "coordinator",
        model: { provider: "claude", model: "opus" },
        permission_mode: "manual",
        status: { type: "running" },
        token_usage: { input: 0, output: 0, cache_read: 0, cache_write: 0 },
      },
    ]),
  ).toBe("coordinator");
});

test("Add record validation catches empty title and bad tags", () => {
  const empty = validateAddRecord(emptyAddRecordDraft());
  expect(hasAddRecordErrors(empty)).toBe(true);
  expect(empty.title).toBe("Enter a title.");
  expect(parseTags("Auth, billing")).toEqual(["auth", "billing"]);
  const bad = validateAddRecord({
    kind: "fact",
    title: "Stripe retries",
    body: "Handlers must be idempotent.",
    tags: "Not Valid",
  });
  expect(bad.tags).toContain("lowercase");
});
