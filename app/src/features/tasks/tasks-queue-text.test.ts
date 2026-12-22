import { expect, test } from "nsh/test";
import type { MergeEntryDto, ProjectRepo } from "../../generated";
import { formatClockHm } from "../../ui";
import {
  queuePlace,
  queueReason,
  queueSections,
  queueStepChips,
  queueStepLabel,
  queueTabLabel,
  queueTaskTitle,
  repoHasChecks,
  repoQueueNote,
  taskHoldsQueue,
} from "./tasks-queue-text";

const REPO: ProjectRepo = {
  id: "r1",
  name: "backend",
  path: "/tmp/backend",
  default_branch: "main",
  merge_checks: [{ name: "fmt", argv: ["cargo", "fmt"] }],
};

const BARE: ProjectRepo = {
  id: "r2",
  name: "docs",
  path: "/tmp/docs",
  default_branch: "main",
};

function entry(
  id: string,
  step: MergeEntryDto["step"],
  queuedAt: number,
  repo = "r1",
): MergeEntryDto {
  return {
    id,
    project: "p1",
    task: `t-${id}`,
    repo,
    repo_name: repo === "r1" ? "backend" : "docs",
    branch: `kas/${id}`,
    target: "main",
    step,
    attempts: 0,
    queued_at: queuedAt,
    updated_at: queuedAt,
  };
}

test("queued label uses place in the repository", () => {
  const first = entry("a", { type: "checking", done: 1, total: 3 }, 1);
  const second = entry("b", { type: "queued" }, 2);
  expect(queueStepLabel(second, [first, second])).toBe("Queued #2");
  expect(queuePlace(second, [first, second])).toBe(2);
});

test("live steps and D51 updating copy", () => {
  const updating = entry("a", { type: "updating" }, 1);
  expect(queueStepLabel(updating, [updating])).toBe("Updating");
  expect(
    queueStepLabel(
      entry("a", { type: "checking", done: 2, total: 3 }, 1),
      [],
    ),
  ).toBe("Running checks 2/3");
  expect(queueStepLabel(entry("a", { type: "advancing" }, 1), [])).toBe("Merging");
  const merged = entry("a", { type: "merged" }, 1);
  expect(queueStepLabel(merged, [merged])).toBe(
    `Merged ${formatClockHm(merged.updated_at)}`,
  );
});

test("sent back and blocked include the reason without a run id", () => {
  const sent = entry("a", {
    type: "sent_back",
    reason: { type: "check_failed", check: "fmt", run: "c1" },
  }, 1);
  expect(queueStepLabel(sent, [sent])).toBe("Sent back");
  expect(queueReason(sent.step)).toBe("check fmt failed");
  const blocked = entry("b", {
    type: "blocked",
    reason: { type: "target_moving" },
  }, 2);
  expect(queueReason(blocked.step)).toBe("target kept moving");
});

test("step chips follow Updating, Checks, Merge", () => {
  const chips = queueStepChips({ type: "checking", done: 2, total: 3 });
  expect(chips.map((chip) => chip.label)).toEqual([
    "Updating",
    "Checks 2/3",
    "Merge",
  ]);
  expect(chips[1]?.selected).toBe(true);
  const failed = queueStepChips({
    type: "sent_back",
    reason: { type: "conflicts", files: ["a.rs"] },
  });
  expect(failed[0]?.failed).toBe(true);
});

test("sections keep repos without checks", () => {
  const sections = queueSections(
    [REPO, BARE],
    [entry("a", { type: "queued" }, 1)],
  );
  expect(sections).toHaveLength(2);
  expect(sections[0]?.optedIn).toBe(true);
  expect(sections[1]?.optedIn).toBe(false);
  expect(repoHasChecks(BARE)).toBe(false);
  expect(repoQueueNote(sections[1]!)).toContain("approve merges directly");
  expect(queueTabLabel(0)).toBe("Merge queue");
  expect(queueTabLabel(3)).toBe("Merge queue 3");
});

test("queue rows use the task title, not a short id", () => {
  expect(
    queueTaskTitle("11111111-1111-4111-8111-111111111201", [
      {
        id: "11111111-1111-4111-8111-111111111201",
        project_id: "p1",
        title: "Catalog search",
        spec: { description: "", steps: [], files: [], acceptance: [] },
        role: "backend",
        status: { type: "review" },
        depends_on: [],
        active_ms: 0,
      },
    ]),
  ).toBe("Catalog search");
  expect(queueTaskTitle("missing", null)).toBe("Untitled task");
});

test("active and blocked entries hold Approve", () => {
  const checking = entry("a", { type: "checking", done: 1, total: 3 }, 1);
  const blocked = entry("b", {
    type: "blocked",
    reason: { type: "target_moving" },
  }, 2);
  const sent = entry("c", {
    type: "sent_back",
    reason: { type: "conflicts", files: ["a.rs"] },
  }, 3);
  expect(taskHoldsQueue(checking.task, [checking])).toBe(true);
  expect(taskHoldsQueue(blocked.task, [blocked])).toBe(true);
  expect(taskHoldsQueue(sent.task, [sent])).toBe(false);
});
