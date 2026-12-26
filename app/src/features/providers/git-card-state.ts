import type { GitSetupDto } from "../../generated";
import type { StatusKind } from "../../ui";

export type GitCardState =
  | "checking"
  | "unknown"
  | "not_installed"
  | "installing"
  | "no_identity"
  | "ready"
  | "skipped";

export type GitCardInputs = {
  readonly setup: GitSetupDto | null;
  /** The first check has not answered yet. */
  readonly loading: boolean;
  /** An install was started and git is not there yet. */
  readonly installing: boolean;
  readonly skipped: boolean;
  /** The user pressed "Change name or email" on a ready card. */
  readonly editing: boolean;
};

/** Both global identity fields are set. */
export function hasIdentity(setup: GitSetupDto): boolean {
  return (setup.name ?? "") !== "" && (setup.email ?? "") !== "";
}

/**
 * Which body the card shows. No answer yet is "checking", never "not installed": the first
 * `get_git_setup` decides. Skipping only hides a missing git, never an installed one.
 */
export function gitCardState(input: GitCardInputs): GitCardState {
  const setup = input.setup;
  if (setup == null) {
    return input.loading ? "checking" : "unknown";
  }
  if (!setup.installed) {
    if (input.installing) {
      return "installing";
    }
    return input.skipped ? "skipped" : "not_installed";
  }
  if (input.editing || !hasIdentity(setup)) {
    return "no_identity";
  }
  return "ready";
}

export type GitCardPill = { readonly status: StatusKind; readonly label: string };

const PILLS: Record<GitCardState, GitCardPill> = {
  checking: { status: "idle", label: "Checking…" },
  unknown: { status: "idle", label: "Unknown" },
  not_installed: { status: "failed", label: "Not installed" },
  installing: { status: "running", label: "Installing" },
  no_identity: { status: "waiting", label: "Needs your name" },
  ready: { status: "done", label: "Ready" },
  skipped: { status: "idle", label: "Skipped" },
};

/** The badge in the card header. */
export function gitCardPill(state: GitCardState): GitCardPill {
  return PILLS[state];
}

export type GitIdentityErrors = {
  readonly name?: string;
  readonly email?: string;
};

/** Same rules as the daemon: a name, and an email like `name@example.com`. */
export function validateGitIdentity(name: string, email: string): GitIdentityErrors {
  const mail = email.trim();
  const at = mail.indexOf("@");
  const validMail =
    at > 0 && at < mail.length - 1 && !/\s/.test(mail);
  return {
    ...(name.trim() === "" ? { name: "Enter your name" } : {}),
    ...(validMail ? {} : { email: "Enter an email address like name@example.com" }),
  };
}

/** True when `validateGitIdentity` found nothing wrong. */
export function identityIsValid(errors: GitIdentityErrors): boolean {
  return errors.name == null && errors.email == null;
}
