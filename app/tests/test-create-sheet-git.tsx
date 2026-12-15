import {
  FIXTURE_GIT,
  mountCreateSheetHarness,
} from "../src/features/projects/new-project/sheet-harness";

mountCreateSheetHarness({
  folderPath: "/tmp/payments-gateway",
  scan: FIXTURE_GIT,
});
