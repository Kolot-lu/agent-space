import { mountAutonomyHarness } from "./autonomy-harness-mount";

mountAutonomyHarness({
  view: "settings",
  budget: true,
  stopped: true,
  tools: false,
});
