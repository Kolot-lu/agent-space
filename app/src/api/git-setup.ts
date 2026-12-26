import type { GitSetupDto } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Whether git is installed, the global commit identity and the install route (`get_git_setup`).
 */
export async function getGitSetup(client: DaemonClient): Promise<GitSetupDto> {
  const outcome = await client.request({ type: "get_git_setup" });
  return expectOutput(outcome, "git_setup", "get_git_setup").setup;
}

/**
 * Starts the git install for this system: macOS opens Apple's installer and returns at once,
 * Windows returns when winget is done, Linux changes nothing (`install_git`).
 */
export async function installGit(client: DaemonClient): Promise<GitSetupDto> {
  const outcome = await client.request({ type: "install_git" });
  return expectOutput(outcome, "git_setup", "install_git").setup;
}

/**
 * Saves the global git `user.name` and `user.email` (`set_git_identity`).
 */
export async function setGitIdentity(
  client: DaemonClient,
  name: string,
  email: string,
): Promise<GitSetupDto> {
  const outcome = await client.request({ type: "set_git_identity", name, email });
  return expectOutput(outcome, "git_setup", "set_git_identity").setup;
}
