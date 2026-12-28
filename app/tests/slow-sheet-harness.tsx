import {
  FIXTURE_GIT,
  mountCreateSheetHarness,
} from "../src/features/projects/new-project/sheet-harness";

/** A folder that takes a while to inspect, like one on another device. */
export function mountSlowSheet(outcome: "ready" | "error"): void {
  mountCreateSheetHarness({
    folderPath: "/tmp/payments-gateway",
    inspect: (path) =>
      new Promise((resolve, reject) => {
        setTimeout(() => {
          if (outcome === "ready") {
            resolve({ ...FIXTURE_GIT, root: path });
          } else {
            reject(new Error("permission denied"));
          }
        }, 500);
      }),
  });
}
