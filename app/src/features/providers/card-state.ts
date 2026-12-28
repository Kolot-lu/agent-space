import type {
  AccountLabel,
  InstallProgress,
  InstallStep,
  ProviderSetupState,
  ProviderSetupStatus,
} from "../../generated";
import type { StatusKind } from "../../ui";

/** Status pill for a setup card header. */
export function setupBadgeStatus(state: ProviderSetupState): StatusKind {
  switch (state) {
    case "not_installed":
      return "todo";
    case "installing":
    case "signing_in":
      return "running";
    case "needs_sign_in":
      return "waiting";
    case "ready":
      return "done";
    case "problem":
      return "failed";
    case "found":
      return "review";
  }
}

/** Short pill label matching the design. */
export function setupBadgeLabel(state: ProviderSetupState): string {
  switch (state) {
    case "not_installed":
      return "Not installed";
    case "installing":
      return "Installing";
    case "needs_sign_in":
      return "Needs sign-in";
    case "signing_in":
      return "Signing in…";
    case "ready":
      return "Ready";
    case "problem":
      return "Problem";
    case "found":
      return "Found on this computer";
  }
}

/**
 * Header pill for a setup card. While the daemon cannot tell yet whether an API key is
 * stored (its secrets vault is still opening) the card says it is checking.
 */
export function setupBadge(status: ProviderSetupStatus): { status: StatusKind; label: string } {
  if (status.checking === true) {
    return { status: "running", label: "Checking…" };
  }
  if (status.state === "problem" && status.adapter_download != null) {
    return { status: "waiting", label: "Needs download" };
  }
  return { status: setupBadgeStatus(status.state), label: setupBadgeLabel(status.state) };
}

/** Size of the adapter download, or nothing while the release could not be read. */
export function adapterSize(status: ProviderSetupStatus): string | undefined {
  const bytes = status.adapter_download?.bytes;
  return bytes == null ? undefined : `${Math.ceil(bytes / 1_000_000)} MB`;
}

/** Border accent class for the card shell. */
export function setupCardBorderClass(state: ProviderSetupState): string {
  switch (state) {
    case "problem":
      return "border-s-fail";
    case "found":
    case "signing_in":
      return "border-primary";
    default:
      return "border-border";
  }
}

/** Account line for a ready / found card. */
export function formatAccountLabel(account: AccountLabel | undefined): string {
  if (account == null) {
    return "Signed in";
  }
  const email = account.email?.trim() ?? "";
  const plan = account.plan?.trim() ?? "";
  if (email !== "" && plan !== "") {
    return `${email} · ${plan}`;
  }
  if (email !== "") {
    return email;
  }
  if (plan !== "") {
    return plan;
  }
  return "Signed in";
}

const INSTALL_ORDER: readonly InstallStep[] = ["download", "verify", "unpack"];

/** Human label for an install step (design uses Done for the last stage). */
export function installStepLabel(step: InstallStep): string {
  switch (step) {
    case "download":
      return "Downloading";
    case "verify":
      return "Verifying";
    case "unpack":
      return "Done";
  }
}

/**
 * Percent for the install progress bar from bytes or step position.
 */
export function installPercent(progress: InstallProgress | undefined): number {
  if (progress == null) {
    return 0;
  }
  const total = progress.total_bytes;
  if (total != null && total > 0) {
    return Math.max(0, Math.min(100, Math.round((progress.done_bytes / total) * 100)));
  }
  const index = INSTALL_ORDER.indexOf(progress.step);
  if (index < 0) {
    return 0;
  }
  if (progress.step === "download") {
    return 42;
  }
  if (progress.step === "verify") {
    return 88;
  }
  return 100;
}

/** True when at least one status is ready (first-run Continue). */
export function providersAllowContinue(
  statuses: readonly ProviderSetupStatus[] | null,
): boolean {
  if (statuses == null) {
    return false;
  }
  return statuses.some((status) => status.state === "ready");
}

/** Count of ready providers among the listed statuses. */
export function readyProviderCount(statuses: readonly ProviderSetupStatus[]): number {
  return statuses.filter((status) => status.state === "ready").length;
}

/** True when setup reports `ready` (Models / New agent “Not set up” chip). */
export function setupProviderIsReady(
  status: ProviderSetupStatus | null | undefined,
): boolean {
  return status?.state === "ready";
}
