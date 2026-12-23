import { expect, test } from "nsh/test";
import { DaemonError } from "./errors";
import { forwardOps } from "./forwards";
import { createFakeSidecar } from "./sidecar-fake";

const OPEN = { device: "dev1", remote_port: 5173, local_port: 5173, state: "open" } as const;

test("each call sends the matching /control request and returns its output", async () => {
  const sidecar = createFakeSidecar({ forwards: [{ ...OPEN, device: "dev2", remote_port: 9000, local_port: 9000 }] });
  const ops = forwardOps(sidecar);
  expect(await ops.openForward("dev1", 5173)).toEqual(OPEN);
  expect((await ops.listForwards("dev1")).map((f) => f.remote_port)).toEqual([5173]);
  expect((await ops.listForwards()).length).toBe(2);
  await ops.closeForward("dev1", 5173);
  expect(await ops.listForwards("dev1")).toEqual([]);
  expect(sidecar.log()).toEqual([
    { type: "open_forward", device: "dev1", port: 5173 },
    { type: "list_forwards", device: "dev1" },
    { type: "list_forwards", device: undefined },
    { type: "close_forward", device: "dev1", local_port: 5173 },
    { type: "list_forwards", device: "dev1" },
  ]);
});

test("a refusal becomes a DaemonError with the sidecar message", async () => {
  const sidecar = createFakeSidecar({ forwardError: "this connection cannot forward ports" });
  const ops = forwardOps(sidecar);
  const error = await ops.openForward("dev1", 5173).catch((e: unknown) => e);
  expect(error instanceof DaemonError).toBe(true);
  expect((error as DaemonError).message).toContain("this connection cannot forward ports");
});

test("forwards_changed reaches subscribers; other events do not", () => {
  const sidecar = createFakeSidecar();
  const seen: string[] = [];
  const stop = forwardOps(sidecar).onForwardsChanged((device) => seen.push(device));
  sidecar.emit({ type: "forwards_changed", device: "dev1" });
  sidecar.emit({ type: "device_status_changed", device: "dev1", status: { state: "connecting" } });
  stop();
  sidecar.emit({ type: "forwards_changed", device: "dev2" });
  expect(seen).toEqual(["dev1"]);
});
