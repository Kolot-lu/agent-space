import type { PermissionRequest } from "../../generated";

/** Callback used by inbox and agent PermissionBar. */
export type AnswerPermissionFn = (
  request: PermissionRequest,
  optionId: string,
) => void | Promise<void>;
