import type { DaemonClient } from "../../api";

/**
 * Waits until the daemon client is authenticated, or the owner is gone.
 */
export async function waitUntilOpen(
  client: DaemonClient,
  isAlive: () => boolean = () => true,
): Promise<void> {
  for (let attempt = 0; attempt < 40 && isAlive(); attempt += 1) {
    if (client.status === "open") {
      return;
    }
    await new Promise((resolve) => {
      setTimeout(resolve, 25);
    });
  }
}
