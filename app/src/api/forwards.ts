import type { ForwardRecord } from "../generated";
import { expectControl } from "./sidecar-ops";
import type { SidecarClient } from "./sidecar-client";

/** Typed forward requests of the sidecar `/control` API, and its `forwards_changed` event. */
export type ForwardOps = {
  /** Forwards `port` of `device` to this laptop; resolves with the record the sidecar made. */
  readonly openForward: (device: string, port: number) => Promise<ForwardRecord>;
  readonly closeForward: (device: string, localPort: number) => Promise<void>;
  readonly listForwards: (device?: string) => Promise<ForwardRecord[]>;
  /** Calls `handler` with the device whose forwards changed; returns the unsubscribe function. */
  readonly onForwardsChanged: (handler: (device: string) => void) => () => void;
};

export function forwardOps(client: SidecarClient): ForwardOps {
  return {
    openForward: async (device, port) =>
      (await expectControl(client.request({ type: "open_forward", device, port }), "forward"))
        .forward,
    closeForward: async (device, localPort) => {
      await expectControl(
        client.request({ type: "close_forward", device, local_port: localPort }),
        "done",
      );
    },
    listForwards: async (device) =>
      (await expectControl(client.request({ type: "list_forwards", device }), "forwards")).forwards,
    onForwardsChanged: (handler) =>
      client.subscribe((event) => {
        if (event.type === "forwards_changed") {
          handler(event.device);
        }
      }),
  };
}
