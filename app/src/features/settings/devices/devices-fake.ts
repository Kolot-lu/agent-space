import { signal } from "nsh";
import { createFakeSidecar, type FakeSidecar, type FakeSidecarOptions } from "../../../api";
import type { Command } from "../../../generated";
import { createToolingFake, type FakeReply, type ToolingFake } from "../../tooling/tooling-fake";
import {
  AUDIT,
  DEVICES,
  PAIRED_CLIENTS,
  PAIRING_CODE,
  STATUSES,
} from "./devices-fixtures";

export type DevicesFakeOptions = {
  readonly empty?: boolean;
  readonly addError?: string;
  readonly grant?: FakeSidecarOptions["grant"];
  readonly noClients?: boolean;
};

export type DevicesFake = {
  readonly daemon: ToolingFake;
  readonly sidecar: FakeSidecar;
  /** Sidecar requests, one JSON per line (codes redacted). */
  readonly sidecarLog: () => string;
};

/** Fake sidecar and fake local daemon for the Devices screen. */
export function createDevicesFake(options: DevicesFakeOptions = {}): DevicesFake {
  const log = signal("");
  const sidecar = createFakeSidecar({
    devices: options.empty === true ? [] : DEVICES,
    statuses: STATUSES,
    addError: options.addError,
    grant: options.grant,
    onRequest: (request) =>
      log.update((prev) => (prev === "" ? "" : `${prev}\n`) + JSON.stringify(request)),
  });
  let clients = options.noClients === true ? [] : [...PAIRED_CLIENTS];
  const answer = (command: Command): FakeReply => {
    switch (command.type) {
      case "create_pairing_code":
        return {
          type: "pairing_code",
          code: { ...PAIRING_CODE, permission: command.permission },
        };
      case "list_paired_clients":
        return { type: "paired_clients", clients };
      case "revoke_client":
        clients = clients.filter((c) => c.key !== command.key);
        return { type: "done" };
      case "list_remote_audit":
        return { type: "remote_audit", entries: AUDIT.slice(0, command.limit) };
      default:
        return { fail: "unexpected command" };
    }
  };
  return {
    daemon: createToolingFake("devices-harness", answer),
    sidecar,
    sidecarLog: () => log(),
  };
}
