import type {
  Event,
  InstallProgress,
  ProviderSetupStatus,
  SensitiveString,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Lists setup status for every available provider (`provider_statuses`).
 */
export async function providerStatuses(
  client: DaemonClient,
): Promise<ProviderSetupStatus[]> {
  const outcome = await client.request({ type: "provider_statuses" });
  return expectOutput(outcome, "provider_statuses", "provider_statuses").statuses;
}

/**
 * Setup status for one provider (`provider_status`).
 */
export async function providerStatus(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({ type: "provider_status", provider });
  return expectOutput(outcome, "provider_status", "provider_status").status;
}

/**
 * Records `path` as the binary to launch (`provider_use_binary`).
 */
export async function providerUseBinary(
  client: DaemonClient,
  provider: string,
  path: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({
    type: "provider_use_binary",
    provider,
    path,
  });
  return expectOutput(outcome, "provider_status", "provider_use_binary").status;
}

/**
 * Stores an API key (`provider_set_api_key`). The key is not echoed back.
 */
export async function providerSetApiKey(
  client: DaemonClient,
  provider: string,
  key: SensitiveString,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({
    type: "provider_set_api_key",
    provider,
    key,
  });
  return expectOutput(outcome, "provider_status", "provider_set_api_key").status;
}

/**
 * Removes the stored API key (`provider_clear_api_key`).
 */
export async function providerClearApiKey(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({
    type: "provider_clear_api_key",
    provider,
  });
  return expectOutput(outcome, "provider_status", "provider_clear_api_key").status;
}

/**
 * Starts an app-managed install (`provider_install`).
 */
export async function providerInstall(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({ type: "provider_install", provider });
  return expectOutput(outcome, "provider_status", "provider_install").status;
}

/**
 * Cancels an in-flight app-managed install (`provider_cancel_install`).
 */
export async function providerCancelInstall(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({
    type: "provider_cancel_install",
    provider,
  });
  return expectOutput(outcome, "provider_status", "provider_cancel_install").status;
}

/**
 * Installs the latest version (`provider_update`).
 */
export async function providerUpdate(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({ type: "provider_update", provider });
  return expectOutput(outcome, "provider_status", "provider_update").status;
}

/**
 * Removes app-managed install directories (`provider_remove`).
 */
export async function providerRemove(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({ type: "provider_remove", provider });
  return expectOutput(outcome, "provider_status", "provider_remove").status;
}

/**
 * Starts a browser sign-in (`provider_sign_in`).
 */
export async function providerSignIn(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({ type: "provider_sign_in", provider });
  return expectOutput(outcome, "provider_status", "provider_sign_in").status;
}

/**
 * Re-opens the login URL for an in-flight sign-in (`provider_sign_in_reopen`).
 */
export async function providerSignInReopen(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({
    type: "provider_sign_in_reopen",
    provider,
  });
  return expectOutput(outcome, "provider_status", "provider_sign_in_reopen").status;
}

/**
 * Cancels an in-flight sign-in (`provider_sign_in_cancel`).
 */
export async function providerSignInCancel(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({
    type: "provider_sign_in_cancel",
    provider,
  });
  return expectOutput(outcome, "provider_status", "provider_sign_in_cancel").status;
}

/**
 * Forgets credentials KAS holds (`provider_sign_out`). Does not run CLI logout.
 */
export async function providerSignOut(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({ type: "provider_sign_out", provider });
  return expectOutput(outcome, "provider_status", "provider_sign_out").status;
}

/**
 * Runs the provider CLI logout, then re-reads status (`provider_sign_out_everywhere`).
 */
export async function providerSignOutEverywhere(
  client: DaemonClient,
  provider: string,
): Promise<ProviderSetupStatus> {
  const outcome = await client.request({
    type: "provider_sign_out_everywhere",
    provider,
  });
  return expectOutput(outcome, "provider_status", "provider_sign_out_everywhere")
    .status;
}

export type ProviderStateChangedHandler = (status: ProviderSetupStatus) => void;
export type ProviderInstallProgressHandler = (
  provider: string,
  progress: InstallProgress,
) => void;

/**
 * Subscribes to `provider_state_changed` events. Returns an unsubscribe function.
 */
export function onProviderStateChanged(
  client: DaemonClient,
  handler: ProviderStateChangedHandler,
): () => void {
  return client.subscribe((event: Event) => {
    if (event.type === "provider_state_changed") {
      handler(event.status);
    }
  });
}

/**
 * Subscribes to `provider_install_progress` events. Returns an unsubscribe function.
 */
export function onProviderInstallProgress(
  client: DaemonClient,
  handler: ProviderInstallProgressHandler,
): () => void {
  return client.subscribe((event: Event) => {
    if (event.type === "provider_install_progress") {
      handler(event.provider, event.progress);
    }
  });
}
