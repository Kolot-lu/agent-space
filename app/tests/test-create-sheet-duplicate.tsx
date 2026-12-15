import {
  FIXTURE_GIT,
  mountCreateSheetHarness,
} from "../src/features/projects/new-project/sheet-harness";
import type { Project } from "../src/generated";

const EXISTING: Project = {
  id: "11111111-1111-4111-8111-111111111111",
  name: "shop-api",
  created_at: 1,
  root: "/Users/demo/shop-api",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [
    {
      id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
      name: "main",
      path: "/Users/demo/shop-api",
      default_branch: "main",
    },
  ],
};

mountCreateSheetHarness({
  folderPath: "/Users/demo/shop-api/",
  scan: { ...FIXTURE_GIT, root: "/Users/demo/shop-api" },
  existingProjects: [EXISTING],
});
