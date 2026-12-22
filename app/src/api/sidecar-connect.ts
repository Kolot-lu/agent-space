import { defaultDaemonDataDir } from "./daemon-paths";
import { createSidecarClient, type SidecarClient } from "./sidecar-client";
import { ensureSidecarRunning, readSidecarToken } from "./sidecar";

/**
 * Starts `kas connect` if needed, reads its token and opens the control link.
 * Throws {@link DaemonError} values for Doctor-style reporting.
 */
export async function connectSidecar(
  dataDir: string = defaultDaemonDataDir(),
): Promise<SidecarClient> {
  await ensureSidecarRunning({ dataDir });
  const client = createSidecarClient({ token: await readSidecarToken(dataDir) });
  client.start();
  return client;
}
