import { errorMessage } from "../../api";

const BANNER_PREFIX = "Could not check for updates: ";

/**
 * Turns an app-side update check failure into a banner line, or `null` when the
 * manifest is simply missing (HTTP 404).
 */
export function appUpdateCheckBannerError(err: unknown): string | null {
  const raw = errorMessage(err);
  if (isMissingReleaseManifest(raw)) {
    return null;
  }
  return `${BANNER_PREFIX}${shortCheckReason(withoutUrls(raw))}`;
}

function isMissingReleaseManifest(message: string): boolean {
  return /HTTP\s+404\b/i.test(message);
}

function withoutUrls(message: string): string {
  return message
    .replace(/https?:\/\/\S+/gi, "")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^:\s*/, "");
}

function shortCheckReason(message: string): string {
  if (message === "") {
    return "the check failed";
  }
  const http = message.match(/HTTP\s+(\d+)\b/i);
  if (http != null) {
    return `the server answered ${http[1]}`;
  }
  if (/network|enotfound|econnrefused|timed out|timeout|offline|internet/i.test(message)) {
    return "no internet connection";
  }
  return message;
}
