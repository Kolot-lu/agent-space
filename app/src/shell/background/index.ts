export {
  createBackgroundSession,
  type AttachedInBackground,
  type BackgroundDaemonOps,
  type BackgroundSession,
  type BackgroundSessionDeps,
  type QuitAnswer,
  type ServiceState,
} from "./controller";
export {
  agentCountLabel,
  appOwnsDaemon,
  backgroundLabel,
  planQuit,
  ranWithoutApp,
  type QuitPlan,
} from "./model";
export { closeQuitsApp, interceptQuit, nshQuitApp, type QuitApp } from "./quit-hook";
export { QuitDialog, type QuitDialogProps } from "./quit-dialog";
export { BackgroundStatus, type BackgroundStatusProps } from "./background-status";
