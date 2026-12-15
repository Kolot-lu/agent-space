import {
  FIXTURE_MULTI,
  mountCreateSheetHarness,
} from "../src/features/projects/new-project/sheet-harness";

mountCreateSheetHarness({
  folderPath: "/tmp/mobile-suite",
  scan: FIXTURE_MULTI,
});
