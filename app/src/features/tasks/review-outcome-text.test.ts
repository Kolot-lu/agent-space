import { expect, test } from "nsh/test";
import {
  dirtyMessage,
  doneMessage,
  queuedMessage,
  refusalTitle,
} from "./review-outcome-text";

test("doneMessage keeps one-repo short form", () => {
  expect(
    doneMessage(
      [
        {
          repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          repo_name: "shop-api",
          commit: "abcdef0123456789",
        },
      ],
      "main",
    ),
  ).toBe("Merged into main (abcdef0).");
});

test("doneMessage names repos when several merges", () => {
  expect(
    doneMessage(
      [
        {
          repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          repo_name: "shop-api",
          commit: "aaaaaaaa",
        },
        {
          repo: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
          repo_name: "web",
          commit: undefined,
        },
      ],
      "main",
    ),
  ).toBe("Merged: shop-api (aaaaaaa), web (nothing to merge).");
});

test("refusalTitle names repos when several", () => {
  expect(
    refusalTitle("Conflicts", [
      {
        repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        repo_name: "shop-api",
        files: ["a.rs"],
      },
      {
        repo: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        repo_name: "web",
        files: ["b.ts"],
      },
    ]),
  ).toBe("Conflicts in shop-api, web — send it back to the agent to resolve.");
});

test("queuedMessage shows the first queue position", () => {
  expect(
    queuedMessage([
      {
        repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        repo_name: "shop-api",
        position: 2,
      },
    ]),
  ).toBe("Queued for merge (#2)");
});

test("dirtyMessage keeps one-repo form", () => {
  expect(
    dirtyMessage(
      [
        {
          repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          repo_name: "shop-api",
          files: ["README.md"],
        },
      ],
      "main",
    ),
  ).toBe(
    "Your main checkout has uncommitted changes: README.md. Commit or stash them, then approve again.",
  );
});
