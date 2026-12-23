import { expect, test } from "nsh/test";
import { bannerView, type BannerInput } from "./banner-model";
import {
  APPLIED,
  APPLIED_PARTIAL,
  APPLYING,
  DOWNLOADING,
  DRAINING,
  FAILED,
  READY,
  ROLLED_BACK,
  sampleStatus,
} from "./fixtures";

const view = (input: Partial<BannerInput>) =>
  bannerView({ status: null, result: null, app: null, ...input });

test("nothing to say when idle, checking or only available", () => {
  expect(view({ status: sampleStatus() })).toEqual(null);
  expect(view({ status: sampleStatus({ phase: "checking" }) })).toEqual(null);
  expect(view({ status: sampleStatus({ phase: "available", available: "0.8.0" }) })).toEqual(null);
});

test("ready in When-idle mode says it installs when agents are idle", () => {
  const banner = view({ status: READY });
  expect(banner?.kind).toBe("ready");
  expect(banner?.title).toBe("Update 0.8.0 ready");
  expect(banner?.hint).toBe("Installs when agents are idle.");
  expect(banner?.actions.map((a) => a.label)).toEqual(["Update now"]);
});

test("ready in Manual mode only offers Update now", () => {
  const banner = view({
    status: sampleStatus({ phase: "ready", available: "0.8.0", settings: { check: true, install: "manual" } }),
  });
  expect(banner?.hint).toBeUndefined();
  expect(banner?.actions.map((a) => a.id)).toEqual(["update_now"]);
});

test("draining names the busy agents and offers force and cancel", () => {
  const banner = view({ status: DRAINING });
  expect(banner?.title).toBe("3 agents are working. Install when they finish.");
  expect(banner?.actions.map((a) => a.label)).toEqual(["Stop agents and update now", "Cancel update"]);
  const one = view({ status: sampleStatus({ phase: "draining", available: "0.8.0", waiting_for: ["a"] }) });
  expect(one?.title).toBe("1 agent is working. Install when they finish.");
});

test("downloading shows the percent from progress", () => {
  const banner = view({ status: DOWNLOADING });
  expect(banner?.kind).toBe("downloading");
  expect(banner?.percent).toBe(44);
  expect(banner?.actions).toEqual([]);
});

test("applying lists the three steps", () => {
  const banner = view({ status: APPLYING });
  expect(banner?.title).toBe("Updating to 0.8.0");
  expect(banner?.steps).toEqual(["Backing up", "Installing", "Restarting"]);
});

test("applied result is dismissable and lists agents that did not resume", () => {
  const banner = view({ status: APPLIED, result: APPLIED.last_result });
  expect(banner?.title).toBe("Updated to 0.8.0");
  expect(banner?.actions.map((a) => a.id)).toEqual(["dismiss"]);
  const partial = view({ status: APPLIED_PARTIAL, result: APPLIED_PARTIAL.last_result });
  expect(partial?.hint).toBe("2 agents did not resume:");
  expect(partial?.notResumed).toEqual(["agent-b", "agent-c"]);
});

test("rolled back says the previous version is back and what is lost", () => {
  const banner = view({ status: ROLLED_BACK, result: ROLLED_BACK.last_result });
  expect(banner?.title).toBe("Update failed, previous version restored");
  expect(banner?.hint).toContain("migration 0042_task_checkpoints failed");
  expect(banner?.hint).toContain("Changes made after the update started are not kept.");
});

test("failed shows the reason and that nothing was installed", () => {
  const banner = view({ status: FAILED, result: FAILED.last_result });
  expect(banner?.title).toBe("Update to 0.8.0 failed");
  expect(banner?.hint).toBe("The download did not match its checksum. Nothing was installed.");
});

test("a daemon phase wins over an old result, and an app update shows when the daemon is quiet", () => {
  expect(view({ status: READY, result: APPLIED.last_result })?.kind).toBe("ready");
  const app = view({ status: sampleStatus(), app: { version: "0.8.0", busy: false } });
  expect(app?.kind).toBe("app_ready");
  expect(app?.title).toBe("App update 0.8.0 ready");
  expect(view({ app: { version: "0.8.0", busy: true } })?.kind).toBe("app_installing");
});
