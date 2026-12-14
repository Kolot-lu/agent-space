import { visibleProviders } from "../../dev-mode";
import type { DoctorReport, ProviderCheck, ToolCheck } from "../../generated";
import type { StatusKind } from "../../ui";

/** Whether a provider check looks usable for first-run Continue. */
export function isProviderReady(check: ProviderCheck): boolean {
  if (!check.installed) {
    return false;
  }
  if (check.problems.length > 0) {
    return false;
  }
  if (check.logged_in === false) {
    return false;
  }
  return true;
}

/** Whether a tool check (e.g. git) is installed. */
export function isToolReady(check: ToolCheck): boolean {
  return check.installed;
}

/** True when first-run may continue to Projects (one ready provider and git). */
export function doctorAllowsContinue(report: DoctorReport | null): boolean {
  if (report == null) {
    return false;
  }
  const listed = visibleProviders(
    report.providers.map((check) => ({ id: check.provider, check })),
  ).map((row) => row.check);
  const readyProviders = listed.filter((check) => isProviderReady(check)).length;
  if (readyProviders === 0) {
    return false;
  }
  return report.tools.some((check) => check.name === "git" && isToolReady(check));
}

/** Badge status for a provider row. */
export function providerStatus(check: ProviderCheck): StatusKind {
  if (!check.installed) {
    return "failed";
  }
  if (check.logged_in === false || check.problems.length > 0) {
    return "failed";
  }
  return "done";
}

/** Badge status for a tool row. */
export function toolStatus(check: ToolCheck): StatusKind {
  return check.installed ? "done" : "failed";
}

/** Short badge label for installed yes/no. */
export function installedLabel(installed: boolean): string {
  return installed ? "Yes" : "No";
}

/** Short badge label for signed-in column. */
export function signedInLabel(loggedIn: boolean | undefined, isTool: boolean): string {
  if (isTool) {
    return "n/a";
  }
  if (loggedIn === undefined) {
    return "—";
  }
  return loggedIn ? "Yes" : "No";
}

/** One-line problem summary for the Fix column when there is no fix hint yet. */
export function problemSummary(check: ProviderCheck): string {
  if (check.problems.length > 0) {
    return check.problems.join("; ");
  }
  if (!check.installed) {
    return "Not installed";
  }
  if (check.logged_in === false) {
    return "Not signed in";
  }
  return "Ready";
}
