import type { PermissionRequest, PermissionRequestId } from "../../generated";
import {
  applyPermissionSaved,
  replacePendingPermissions,
} from "./merge-pending";

/**
 * In-memory pending-permission set with id-deduped upserts.
 */
export type PendingPermissionsStore = {
  readonly get: () => PermissionRequest[];
  readonly setAll: (requests: readonly PermissionRequest[]) => void;
  readonly applySaved: (request: PermissionRequest) => void;
  readonly remove: (id: PermissionRequestId) => void;
};

/**
 * Creates a store backed by an external getter/setter (e.g. an nsh signal).
 */
export function createPendingPermissionsStore(
  get: () => PermissionRequest[],
  set: (next: PermissionRequest[]) => void,
): PendingPermissionsStore {
  return {
    get,
    setAll(requests) {
      set(replacePendingPermissions(requests));
    },
    applySaved(request) {
      set(applyPermissionSaved(get(), request));
    },
    remove(id) {
      set(get().filter((r) => r.id !== id));
    },
  };
}
