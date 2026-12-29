import type { GitSetupDto, ProviderSetupStatus } from "../../generated";
import { createGitSetupStore } from "./git-store";

function base(
  provider: string,
  state: ProviderSetupStatus["state"],
  extra?: Partial<ProviderSetupStatus>,
): ProviderSetupStatus {
  return {
    provider,
    state,
    found: [],
    ...extra,
  };
}

/** Gallery / harness fixtures for every setup card state. */
export const SAMPLE_SETUP_STATUSES: Readonly<Record<string, ProviderSetupStatus>> = {
  not_installed: base("cursor", "not_installed"),
  installing: base("cursor", "installing", {
    install: { step: "download", done_bytes: 42, total_bytes: 100 },
  }),
  found: base("claude", "found", {
    version: "2.1.4",
    found: [{ path: "~/.local/bin/claude", source: "user_install" }],
    binary: { path: "~/.local/bin/claude", source: "user_install" },
    account: { email: "you@example.com", plan: "Claude Max" },
  }),
  needs_sign_in: base("claude", "needs_sign_in", {
    version: "2.1.4",
    binary: { path: "~/.local/bin/claude", source: "app_managed" },
  }),
  signing_in: base("claude", "signing_in", {
    sign_in: { login_url: "https://example.com/login" },
  }),
  ready: base("claude", "ready", {
    version: "2.1.4",
    account: { email: "you@example.com", plan: "Claude Max" },
    auth: "subscription",
  }),
  problem: base("claude", "problem", {
    problem: {
      message: "Your Claude Code session ended. Agents using it are paused until you sign in again.",
      fix: "sign_in",
      fix_command: "claude /login",
    },
  }),
};

/** First-run sample: Claude found, Cursor not installed. */
export const SAMPLE_FIRST_RUN_STATUSES: readonly ProviderSetupStatus[] = [
  SAMPLE_SETUP_STATUSES.found!,
  SAMPLE_SETUP_STATUSES.not_installed!,
];

/** Git installed with a commit identity. */
export const SAMPLE_GIT_READY: GitSetupDto = {
  installed: true,
  version: "2.47.1",
  name: "Ana Lopez",
  email: "ana@example.com",
  install: { kind: "installer" },
};

/** A git setup store fixed on `setup`, with no daemon. */
export function sampleGitSetupStore(setup: GitSetupDto = SAMPLE_GIT_READY) {
  return createGitSetupStore({ initial: setup });
}
