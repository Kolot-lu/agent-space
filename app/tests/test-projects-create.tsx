import {
  FIXTURE_GIT,
  mountCreateSheetHarness,
} from "../src/features/projects/new-project/sheet-harness";

/**
 * Headless create flow: sheet opens on a scanned git folder; Create runs the sequence.
 */
mountCreateSheetHarness({
  folderPath: "/tmp/demo-project",
  scan: {
    ...FIXTURE_GIT,
    root: "/tmp/demo-project",
    repos: [
      {
        path: "/tmp/demo-project",
        has_commits: true,
        default_branch: "main",
      },
    ],
  },
});
