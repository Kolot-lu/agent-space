import type {
  DeviceProfile,
  Event,
  ResourceView,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Facts, budget, limits mode and background gate (`get_resources`).
 */
export async function getResources(client: DaemonClient): Promise<ResourceView> {
  const outcome = await client.request({ type: "get_resources" });
  return expectOutput(outcome, "resources", "get_resources").view;
}

/**
 * Chooses a device profile, or `null` to use the detected one (`set_device_profile`).
 */
export async function setDeviceProfile(
  client: DaemonClient,
  profile: DeviceProfile | null,
): Promise<ResourceView> {
  const outcome = await client.request({
    type: "set_device_profile",
    profile,
  });
  return expectOutput(outcome, "resources", "set_device_profile").view;
}

/**
 * Turns faster background indexing (idle and plugged in) on or off (`set_fast_indexing`).
 */
export async function setFastIndexing(
  client: DaemonClient,
  enabled: boolean,
): Promise<ResourceView> {
  const outcome = await client.request({ type: "set_fast_indexing", enabled });
  return expectOutput(outcome, "resources", "set_fast_indexing").view;
}

/**
 * Lets short checks run beside a heavy command, or not (`set_light_lane`).
 */
export async function setLightLane(
  client: DaemonClient,
  enabled: boolean,
): Promise<ResourceView> {
  const outcome = await client.request({ type: "set_light_lane", enabled });
  return expectOutput(outcome, "resources", "set_light_lane").view;
}

/**
 * Switches command limits back to the profile-derived values (`use_automatic_limits`).
 */
export async function useAutomaticLimits(
  client: DaemonClient,
): Promise<ResourceView> {
  const outcome = await client.request({ type: "use_automatic_limits" });
  return expectOutput(outcome, "resources", "use_automatic_limits").view;
}

export type ResourcesChangedHandler = (view: ResourceView) => void;

/**
 * Subscribes to `resources_changed`. Returns an unsubscribe function.
 */
export function onResourcesChanged(
  client: DaemonClient,
  handler: ResourcesChangedHandler,
): () => void {
  if (typeof client.subscribe !== "function") {
    return () => undefined;
  }
  return client.subscribe((event: Event) => {
    if (event.type === "resources_changed") {
      handler(event.view);
    }
  });
}
