import type { AgentId, UpdateStatus } from "../../generated";

export type BannerActionId = "update_now" | "force" | "cancel" | "dismiss";

export type BannerAction = {
  readonly id: BannerActionId;
  readonly label: string;
  readonly primary?: boolean;
};

export type BannerKind =
  | "ready"
  | "draining"
  | "downloading"
  | "applying"
  | "applied"
  | "rolled_back"
  | "failed"
  | "app_ready"
  | "app_installing";

/** What the banner shows, decided from the daemon status and the app's own update. */
export type BannerView = {
  readonly kind: BannerKind;
  readonly tone: "info" | "warn" | "fail" | "success";
  readonly title: string;
  readonly hint?: string;
  /** Download percent, when the banner shows a progress bar. */
  readonly percent?: number;
  readonly steps?: readonly string[];
  readonly actions: readonly BannerAction[];
  /** Agents the daemon could not resume after the restart. */
  readonly notResumed: readonly AgentId[];
};

/** The app's own update, as far as the banner cares. */
export type AppUpdateFacts = {
  readonly version: string;
  /** The app is downloading or installing it now. */
  readonly busy: boolean;
};

export type BannerInput = {
  readonly status: UpdateStatus | null;
  readonly result: UpdateStatus["last_result"];
  readonly app: AppUpdateFacts | null;
};

export const APPLY_STEPS = ["Backing up", "Installing", "Restarting"] as const;

const UPDATE_NOW: BannerAction = { id: "update_now", label: "Update now", primary: true };
const DISMISS: BannerAction = { id: "dismiss", label: "Dismiss" };

function working(count: number): string {
  return count === 1 ? "1 agent is working." : `${count} agents are working.`;
}

function view(partial: Omit<BannerView, "notResumed"> & { notResumed?: readonly AgentId[] }): BannerView {
  return { notResumed: [], ...partial };
}

function resultView(result: NonNullable<UpdateStatus["last_result"]>): BannerView {
  const outcome = result.outcome;
  if (outcome.type === "applied") {
    return view({
      kind: "applied",
      tone: "success",
      title: `Updated to ${result.to}`,
      hint:
        result.not_resumed.length > 0
          ? `${result.not_resumed.length === 1 ? "1 agent" : `${result.not_resumed.length} agents`} did not resume:`
          : undefined,
      actions: [DISMISS],
      notResumed: result.not_resumed,
    });
  }
  if (outcome.type === "rolled_back") {
    return view({
      kind: "rolled_back",
      tone: "fail",
      title: "Update failed, previous version restored",
      hint: `${outcome.reason} Changes made after the update started are not kept.`,
      actions: [DISMISS],
      notResumed: result.not_resumed,
    });
  }
  return view({
    kind: "failed",
    tone: "fail",
    title: `Update to ${result.to} failed`,
    hint: `${outcome.reason} Nothing was installed.`,
    actions: [DISMISS],
  });
}

/** The banner for the current state, or null when there is nothing to say. */
export function bannerView(input: BannerInput): BannerView | null {
  const status = input.status;
  if (status != null) {
    const version = status.available ?? "";
    switch (status.phase) {
      case "downloading": {
        const progress = status.progress;
        const percent =
          progress != null && progress.total_bytes > 0
            ? Math.min(100, Math.round((progress.done_bytes / progress.total_bytes) * 100))
            : 0;
        return view({
          kind: "downloading",
          tone: "info",
          title: `Downloading update ${version}`,
          hint: progress != null && progress.total_bytes > 0 ? `${percent}%` : undefined,
          percent,
          actions: [],
        });
      }
      case "applying":
        return view({
          kind: "applying",
          tone: "info",
          title: `Updating to ${version}`,
          hint: "Agents are paused. The app reconnects when it is done.",
          steps: APPLY_STEPS,
          actions: [],
        });
      case "draining":
        return view({
          kind: "draining",
          tone: "warn",
          title: `${working(status.waiting_for.length)} Install when they finish.`,
          hint: `Update ${version} is ready.`,
          actions: [
            { id: "force", label: "Stop agents and update now" },
            { id: "cancel", label: "Cancel update" },
          ],
        });
      case "ready":
        return view({
          kind: "ready",
          tone: "info",
          title: `Update ${version} ready`,
          hint: status.settings.install === "when_idle" ? "Installs when agents are idle." : undefined,
          actions: [UPDATE_NOW],
        });
      default:
        break;
    }
  }
  if (input.result != null) {
    return resultView(input.result);
  }
  if (input.app != null) {
    return input.app.busy
      ? view({
          kind: "app_installing",
          tone: "info",
          title: `Installing app update ${input.app.version}`,
          actions: [],
        })
      : view({
          kind: "app_ready",
          tone: "info",
          title: `App update ${input.app.version} ready`,
          hint: "Installs when you quit the app.",
          actions: [UPDATE_NOW],
        });
  }
  return null;
}
