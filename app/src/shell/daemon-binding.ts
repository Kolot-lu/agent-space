import type { DaemonClient } from "../api";
import type { Event } from "../generated";

export type DaemonBinding = {
  readonly client: () => DaemonClient | null;
  readonly attach: (client: DaemonClient) => void;
  readonly detach: () => void;
  readonly load: (
    client: DaemonClient,
    refresh: () => Promise<void>,
  ) => Promise<void>;
};

/**
 * Subscribe a shell session to one daemon client: attach replaces any previous
 * subscription, detach unsubscribes, load attaches then refreshes.
 */
export function createDaemonBinding(
  onEvent: (event: Event) => void,
): DaemonBinding {
  let clientRef: DaemonClient | null = null;
  let unsub: (() => void) | null = null;

  function detach(): void {
    unsub?.();
    unsub = null;
    clientRef = null;
  }

  function attach(client: DaemonClient): void {
    detach();
    clientRef = client;
    unsub = client.subscribe(onEvent);
  }

  async function load(
    client: DaemonClient,
    refresh: () => Promise<void>,
  ): Promise<void> {
    attach(client);
    await refresh();
  }

  return {
    client: () => clientRef,
    attach,
    detach,
    load,
  };
}
