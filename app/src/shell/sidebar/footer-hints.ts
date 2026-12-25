import type { CommandRun, ProviderSetupStatus } from "../../generated";
import type { DeviceEntry } from "../devices/model";

export type FooterHints = {
  readonly devices: string | null;
  readonly commands: string | null;
  readonly providers: string | null;
};

/**
 * Faint hints next to the footer items: "2/3" devices online (only with remote devices),
 * "2 · 1 queued" commands, "2 ready" providers. Null hides a hint.
 */
export function footerHints(input: {
  readonly devices: readonly DeviceEntry[];
  readonly runs: readonly CommandRun[];
  readonly providers: readonly ProviderSetupStatus[];
}): FooterHints {
  const online = input.devices.filter((d) => d.state === "online").length;
  const running = input.runs.filter((r) => r.status.type === "running").length;
  const queued = input.runs.filter((r) => r.status.type === "queued").length;
  const ready = input.providers.filter((p) => p.state === "ready").length;
  return {
    devices: input.devices.length > 1 ? `${online}/${input.devices.length}` : null,
    commands: commandsHint(running, queued),
    providers: ready > 0 ? `${ready} ready` : null,
  };
}

function commandsHint(running: number, queued: number): string | null {
  if (running === 0 && queued === 0) {
    return null;
  }
  return queued === 0 ? String(running) : `${running} · ${queued} queued`;
}
