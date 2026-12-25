import { expect, test } from "nsh/test";
import type { ChangeItemDto, ChangeKindDto, ItemStatusDto } from "../../generated";
import { mapChangeItem } from "./change-item-map";

const REPO = "11111111-1111-4111-8111-111111111111";

test("proposed secret: name and env/scope, value hidden, approve or reject", () => {
  const added = mapChangeItem(
    item(
      { type: "propose_secret", name: "DB_URL", description: "local db", scope: { kind: "project" }, env: "dev" },
      "pending",
      false,
    ),
  );
  expect(added.group).toBe("secrets");
  expect(added.label).toBe("Add secret DB_URL — local db");
  expect(added.source).toBe("dev · whole project · value hidden");
  expect(added.actions).toEqual(["approve", "reject"]);
  const rotated = mapChangeItem(
    item(
      { type: "propose_secret", name: "DB_URL", description: "", scope: { kind: "repo", repo: REPO }, env: "test", existing: REPO },
      "applied",
      true,
    ),
  );
  expect(rotated.label).toBe("New value for secret DB_URL");
  expect(rotated.source).toBe("test · repo scope · value hidden");
  expect(rotated.actions).toEqual(["undo"]);
});

function item(kind: ChangeKindDto, status: ItemStatusDto, hasUndo: boolean): ChangeItemDto {
  return { index: 0, kind, status, error: null, has_undo: hasUndo };
}
