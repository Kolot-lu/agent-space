import type { Event, UpdateStatus } from "../../generated";
import { createToolingFake, type ToolingFake } from "../tooling/tooling-fake";

export type UpdateFake = ToolingFake & {
  /** The daemon's current status. */
  readonly status: () => UpdateStatus;
  /** Changes the status and pushes `UpdateStateChanged`. */
  readonly push: (next: UpdateStatus) => void;
};

/** In-memory daemon that answers the update commands and keeps the status. */
export function createUpdateFake(initial: UpdateStatus): UpdateFake {
  let status = initial;
  const fake = createToolingFake("update-harness", (command) => {
    switch (command.type) {
      case "get_update_status":
        return { type: "update_status", status };
      case "check_for_update":
        status = { ...status, last_check_at: (status.last_check_at ?? 0) + 3 * 3600 };
        return { type: "update_status", status };
      case "apply_update":
        status = { ...status, phase: "applying" };
        return { type: "update_status", status };
      case "cancel_update":
        status = { ...status, phase: "ready", waiting_for: [] };
        return { type: "update_status", status };
      case "set_update_settings":
        status = { ...status, settings: command.settings };
        return { type: "update_settings", settings: command.settings };
      default:
        return { type: "done" };
    }
  });
  return {
    ...fake,
    status: () => status,
    push(next) {
      status = next;
      fake.emit({ type: "update_state_changed", ...next } as Event);
    },
  };
}
