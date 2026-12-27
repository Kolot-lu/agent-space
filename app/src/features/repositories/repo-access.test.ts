import { expect, test } from "nsh/test";
import type { ProjectRepo } from "../../generated";
import { accessText, effectiveAccess } from "./repo-access";

function repo(
  name: string,
  patch: Partial<Pick<ProjectRepo, "roles" | "readers" | "denied" | "primary">> = {},
): ProjectRepo {
  return { id: name, name, path: `/p/${name}`, default_branch: "main", ...patch };
}

const primary = { primary: true };
const cases: readonly [string, readonly ProjectRepo[], readonly string[]][] = [
  ["never chosen, one repo", [repo("a", primary)], ["Default (Write)"]],
  ["Write, one repo", [repo("a", { ...primary, roles: ["qa"] })], ["Write"]],
  ["Read, one repo", [repo("a", { ...primary, readers: ["qa"] })], ["Read"]],
  ["None, one repo", [repo("a", { ...primary, denied: ["qa"] })], ["None"]],
  ["never chosen, two repos", [repo("a", primary), repo("b")], ["Default (Write)", "Default (None)"]],
  [
    "Write elsewhere takes the default away",
    [repo("a", primary), repo("b", { roles: ["qa"] })],
    ["Default (None)", "Write"],
  ],
  [
    "Read elsewhere keeps the default",
    [repo("a", primary), repo("b", { readers: ["qa"] })],
    ["Default (Write)", "Read"],
  ],
  [
    "None on the primary gives nothing instead",
    [repo("a", { ...primary, denied: ["qa"] }), repo("b")],
    ["None", "Default (None)"],
  ],
];

for (const [name, repos, expected] of cases) {
  test(`effective access: ${name}`, () => {
    expect(repos.map((item) => accessText(effectiveAccess(repos, item, "qa")))).toEqual([
      ...expected,
    ]);
  });
}
