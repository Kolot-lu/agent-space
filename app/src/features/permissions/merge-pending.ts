import type { PermissionRequest, PermissionRequestId } from "../../generated";

/**
 * True when the request still needs a user answer.
 */
export function isPendingPermission(request: PermissionRequest): boolean {
  return request.status.type === "pending";
}

/**
 * Upserts a request by id; drops answered/cancelled; keeps pending only.
 * Deduplicates by {@link PermissionRequest.id}.
 */
export function applyPermissionSaved(
  current: readonly PermissionRequest[],
  request: PermissionRequest,
): PermissionRequest[] {
  const without = current.filter((r) => r.id !== request.id);
  if (!isPendingPermission(request)) {
    return without;
  }
  return sortPendingPermissions([...without, request]);
}

/**
 * Replaces the list with pending items only, sorted, unique by id.
 */
export function replacePendingPermissions(
  requests: readonly PermissionRequest[],
): PermissionRequest[] {
  const byId = new Map<PermissionRequestId, PermissionRequest>();
  for (const request of requests) {
    if (isPendingPermission(request)) {
      byId.set(request.id, request);
    }
  }
  return sortPendingPermissions([...byId.values()]);
}

/**
 * Pending requests for one agent, oldest first.
 */
export function pendingForAgent(
  requests: readonly PermissionRequest[],
  agentId: string,
): PermissionRequest[] {
  return requests.filter((r) => r.agent_id === agentId);
}

/**
 * Oldest-first so the first item is "1 of N".
 */
export function sortPendingPermissions(
  requests: readonly PermissionRequest[],
): PermissionRequest[] {
  return [...requests].sort((a, b) => {
    if (a.created_at !== b.created_at) {
      return a.created_at - b.created_at;
    }
    return a.id.localeCompare(b.id);
  });
}
