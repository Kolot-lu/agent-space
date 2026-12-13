export {
  PROTOCOL_VERSION,
  DEFAULT_UI_HOST,
  DEFAULT_UI_PORT,
  RECONNECT_BACKOFF_MS,
  defaultUiUrl,
} from "./constants";
export { DaemonError, type DaemonErrorKind } from "./errors";
export {
  createDaemonClient,
  type ConnStatus,
  type DaemonClient,
  type DaemonClientOptions,
} from "./client";
export {
  defaultDaemonDataDir,
  loadOrCreateUiToken,
  ensureDaemonRunning,
  type EnsureDaemonOptions,
  type EnsureDaemonResult,
} from "./daemon";
export {
  listAgents,
  pauseAgent,
  resumeAgent,
  stopAgent,
  sendInput,
  sendToCoordinator,
  listPendingPermissions,
  answerPermission,
  tailEvents,
  listMessages,
  isNotImplementedError,
  DEFAULT_TAIL_EVENTS_LIMIT,
  DEFAULT_LIST_MESSAGES_LIMIT,
} from "./agents";
