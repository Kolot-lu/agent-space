import { expect, test } from "nsh/test";
import type { Project } from "../../../generated";
import { formatCoordinatorTime, identityFieldMarks } from "./identity-diff";

const BASE: Project = {
  id: "11111111-1111-4111-8111-111111111111",
  name: "shop-api",
  created_at: 1,
  root: "/tmp/shop-api",
  description: "Orders",
  icon: { kind: "emoji", emoji: "🛒", color: "green" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

test("identityFieldMarks flags only changed fields", () => {
  const after: Project = {
    ...BASE,
    name: "shop",
    icon: { kind: "monogram" },
  };
  const marks = identityFieldMarks(BASE, after, 1_700_000_000_000);
  expect(marks.name).toBe(true);
  expect(marks.icon).toBe(true);
  expect(marks.description).toBe(false);
  expect(marks.atMs).toBe(1_700_000_000_000);
});

test("formatCoordinatorTime pads hours and minutes", () => {
  const stamp = Date.UTC(2024, 0, 1, 14, 2, 0);
  const formatted = formatCoordinatorTime(stamp);
  expect(formatted).toMatch(/^\d{2}:\d{2}$/);
});
