import {
  FIXTURE_PLAIN,
  mountCreateSheetHarness,
} from "../src/features/projects/new-project/sheet-harness";

mountCreateSheetHarness({
  folderPath: "/tmp/recipes-app",
  scan: FIXTURE_PLAIN,
});
