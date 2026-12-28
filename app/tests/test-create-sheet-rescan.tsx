import {
  FIXTURE_GIT,
  FIXTURE_MULTI,
  mountCreateSheetHarness,
} from "../src/features/projects/new-project/sheet-harness";

mountCreateSheetHarness({
  folderPath: "/tmp/payments-gateway",
  scan: FIXTURE_GIT,
  rescan: FIXTURE_MULTI,
});
