import { expect, test } from "nsh/test";
import type { PlanPath, ProjectRepo } from "../../generated";
import { formatNodePath, planRepoChip } from "./node-panel";
import type { NodeDetail } from "../../generated";

function repo(id: string, name: string): ProjectRepo {
  return {
    id,
    name,
    path: `/tmp/${name}`,
    default_branch: "main",
  };
}

const path: PlanPath = {
  repo: "22222222-2222-4222-8222-222222222222",
  path: "src/app.ts",
};

test("node path label omits the repo prefix when the project has one repo", () => {
  expect(
    formatNodePath(path, [repo("22222222-2222-4222-8222-222222222222", "main")]),
  ).toBe("src/app.ts");
});

test("node path label prefixes the repo name when the project has two repos", () => {
  expect(
    formatNodePath(path, [
      repo("11111111-1111-4111-8111-111111111111", "backend"),
      repo("22222222-2222-4222-8222-222222222222", "frontend"),
    ]),
  ).toBe("frontend:src/app.ts");
});

test("plan repo chip is hidden for a single-repo project", () => {
  const detail = {
    view: { node: { repo: "22222222-2222-4222-8222-222222222222" } },
  } as NodeDetail;
  expect(
    planRepoChip(detail, [repo("22222222-2222-4222-8222-222222222222", "main")]),
  ).toBe(null);
});

test("plan repo chip names the node repository when the project has two repos", () => {
  const detail = {
    view: { node: { repo: "22222222-2222-4222-8222-222222222222" } },
  } as NodeDetail;
  expect(
    planRepoChip(detail, [
      repo("11111111-1111-4111-8111-111111111111", "backend"),
      repo("22222222-2222-4222-8222-222222222222", "frontend"),
    ]),
  ).toBe("frontend");
});
