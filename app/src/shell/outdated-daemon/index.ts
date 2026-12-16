export {
  createOutdatedDaemonController,
  type OutdatedDaemonController,
  type OutdatedDaemonControllerOptions,
} from "./controller";
export { OutdatedDaemonBanner, type OutdatedDaemonBannerProps } from "./banner";
export {
  OutdatedDaemonConfirmSheet,
  type OutdatedDaemonConfirmSheetProps,
} from "./confirm-sheet";
export {
  phaseFromEnsureResult,
  showsOutdatedBanner,
  type OutdatedDaemonPhase,
} from "./phase";
export { OUTDATED_IDLE_DEBOUNCE_MS, createIdleWatch } from "./idle-watch";
