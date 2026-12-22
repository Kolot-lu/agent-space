import { expect, test } from "nsh/test";
import {
  checksToDto,
  draftsFromRepo,
  parseArgv,
  validateMergeChecks,
} from "./merge-checks";

test("parseArgv drops extra spaces", () => {
  expect(parseArgv("  cargo   test  ")).toEqual(["cargo", "test"]);
});

test("validateMergeChecks rejects empty names, duplicate names and empty argv", () => {
  expect(validateMergeChecks([{ name: "", argv: "cargo test" }])).toBe(
    "Each check name must be 1–40 characters.",
  );
  expect(
    validateMergeChecks([
      { name: "fmt", argv: "cargo fmt" },
      { name: "fmt", argv: "cargo clippy" },
    ]),
  ).toBe("Check names must be unique.");
  expect(validateMergeChecks([{ name: "fmt", argv: "   " }])).toBe(
    "Each check needs 1–32 non-empty arguments.",
  );
});

test("validateMergeChecks accepts a short unique list", () => {
  expect(
    validateMergeChecks([{ name: "fmt", argv: "cargo fmt --all" }]),
  ).toBe(null);
  expect(checksToDto([{ name: " fmt ", argv: "cargo fmt" }])).toEqual([
    { name: "fmt", argv: ["cargo", "fmt"] },
  ]);
});

test("draftsFromRepo reads stored checks", () => {
  expect(
    draftsFromRepo({
      id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1",
      name: "backend",
      path: "/repos/backend",
      default_branch: "main",
      merge_checks: [{ name: "fmt", argv: ["cargo", "fmt"] }],
    }),
  ).toEqual([{ name: "fmt", argv: "cargo fmt" }]);
});
