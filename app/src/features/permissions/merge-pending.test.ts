import { expect, test } from "nsh/test";
import type { PermissionRequest } from "../../generated";
import {
  applyPermissionSaved,
  pendingForAgent,
  replacePendingPermissions,
} from "./merge-pending";

function req(
  id: string,
  agent: string,
  status: PermissionRequest["status"],
  createdAt = 1,
): PermissionRequest {
  return {
    id,
    agent_id: agent,
    tool_title: "rm",
    description: "why",
    options: [{ id: "allow", label: "Allow once", kind: "allow_once" }],
    status,
    created_at: createdAt,
  };
}

test("replacePendingPermissions keeps only pending and dedupes by id", () => {
  const list = replacePendingPermissions([
    req("a", "ag1", { type: "pending" }, 2),
    req("a", "ag1", { type: "pending" }, 1),
    req("b", "ag2", { type: "answered", option_id: "x", by: "user" }),
    req("c", "ag1", { type: "pending" }, 3),
  ]);
  expect(list.map((r) => r.id)).toEqual(["a", "c"]);
  expect(list[0]!.created_at).toBe(1);
});

test("applyPermissionSaved upserts pending and removes answered", () => {
  const start = [req("a", "ag1", { type: "pending" }, 1)];
  const updated = applyPermissionSaved(
    start,
    req("b", "ag2", { type: "pending" }, 2),
  );
  expect(updated.map((r) => r.id)).toEqual(["a", "b"]);
  const answered = applyPermissionSaved(
    updated,
    req("a", "ag1", { type: "answered", option_id: "allow", by: "user" }),
  );
  expect(answered.map((r) => r.id)).toEqual(["b"]);
});

test("pendingForAgent filters by agent id", () => {
  const list = [
    req("a", "ag1", { type: "pending" }),
    req("b", "ag2", { type: "pending" }),
  ];
  expect(pendingForAgent(list, "ag1").map((r) => r.id)).toEqual(["a"]);
});
