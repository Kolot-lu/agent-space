import {
  FIXTURE_NO_COMMITS,
  mountCreateSheetHarness,
} from "../src/features/projects/new-project/sheet-harness";

mountCreateSheetHarness({
  folderPath: "/tmp/new-idea",
  scan: FIXTURE_NO_COMMITS,
});
