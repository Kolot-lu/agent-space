import type { ProviderSetupStatus } from "../../generated";
import { createProviderSetupStore } from "./store";

const STATUSES: ProviderSetupStatus[] = [
  {
    provider: "claude",
    state: "problem",
    found: [],
    binary: { path: "/providers/claude/1.0.0/claude", source: "app_managed" },
    problem: { message: "The Claude Code program is missing", fix: "reinstall" },
  },
  {
    provider: "cursor",
    state: "problem",
    found: [],
    binary: { path: "/usr/local/bin/cursor-agent", source: "user_install" },
    problem: { message: "The Cursor Agent program does not start", fix: "install_copy" },
  },
];

/** A store holding one managed provider with a missing program and one external that won't start. */
export function storeWithProblems() {
  const store = createProviderSetupStore();
  store.seed(STATUSES);
  return store;
}
