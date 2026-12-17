import { expect, test } from "nsh/test";
import type { CommandRun } from "../../generated";
import {
  FINISHED_LIMIT,
  groupCommands,
  trimFinished,
  upsertCommandRun,
} from "./group";

function run(
  id: string,
  status: CommandRun["status"],
  finishedAt?: number,
): CommandRun {
  return {
    id,
    project: "p",
    origin: "run_command",
    argv: ["echo"],
    cwd: "/tmp",
    class: "other",
    wait: "detached",
    status,
    queued_at: 1,
    finished_at: finishedAt,
  };
}

test("groupCommands sorts queued by position and finished newest first", () => {
  const groups = groupCommands([
    run("f1", { type: "exited", code: 0 }, 10),
    run("q2", {
      type: "queued",
      position: 2,
      reason: { type: "heavy_cap", running: 1, cap: 1 },
    }),
    run("r1", { type: "running" }),
    run("q1", {
      type: "queued",
      position: 1,
      reason: { type: "heavy_cap", running: 1, cap: 1 },
    }),
    run("f2", { type: "exited", code: 1 }, 20),
  ]);
  expect(groups.queued.map((item) => item.id)).toEqual(["q1", "q2"]);
  expect(groups.running.map((item) => item.id)).toEqual(["r1"]);
  expect(groups.finished.map((item) => item.id)).toEqual(["f2", "f1"]);
});

test("upsertCommandRun replaces by id and trims finished", () => {
  const finished = Array.from({ length: FINISHED_LIMIT + 3 }, (_, index) =>
    run(`f${index}`, { type: "exited", code: 0 }, index),
  );
  const next = upsertCommandRun(finished, run("f0", { type: "exited", code: 7 }, 99));
  const groups = groupCommands(next);
  expect(groups.finished).toHaveLength(FINISHED_LIMIT);
  expect(groups.finished[0]?.id).toBe("f0");
  expect(groups.finished[0]?.status).toEqual({ type: "exited", code: 7 });
});

test("trimFinished keeps active runs", () => {
  const trimmed = trimFinished([
    run("r", { type: "running" }),
    ...Array.from({ length: FINISHED_LIMIT + 2 }, (_, index) =>
      run(`f${index}`, { type: "killed", by: { type: "user" }, reason: "x" }, index),
    ),
  ]);
  expect(trimmed.some((item) => item.id === "r")).toBe(true);
  expect(trimmed.filter((item) => item.status.type !== "running")).toHaveLength(
    FINISHED_LIMIT,
  );
});
