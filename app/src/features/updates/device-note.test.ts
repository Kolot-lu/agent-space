import { expect, test } from "nsh/test";
import { deviceNoteView } from "./device-note";
import { READY, sampleStatus } from "./fixtures";

test("no status shows nothing, an up to date daemon shows nothing", () => {
  expect(deviceNoteView("VPS", null, "darwin").kind).toBe("hidden");
  expect(deviceNoteView("VPS", sampleStatus(), "darwin").kind).toBe("hidden");
});

test("a ready update offers its version", () => {
  expect(deviceNoteView("VPS", READY, "darwin")).toMatchObject({ kind: "ready", version: "0.8.0" });
});

test("a development build says it cannot update itself and gives the install command", () => {
  const view = deviceNoteView(
    "VPS",
    sampleStatus({
      current: "0.0.0",
      can_install: false,
      cannot_install_reason: "this is a development build from source; it does not update itself",
    }),
    "darwin",
  );
  expect(view).toMatchObject({ kind: "cannot" });
  expect(view.kind === "cannot" && view.command).toContain("install.sh");
});

test("another reason is shown with kas update", () => {
  const view = deviceNoteView("VPS", sampleStatus({ can_install: false, cannot_install_reason: "read-only folder" }), "linux");
  expect(view.kind === "cannot" && view.text).toContain("read-only folder");
  expect(view.kind === "cannot" && view.text).toContain("kas update");
});

test("progress phases show progress text", () => {
  expect(deviceNoteView("VPS", sampleStatus({ phase: "applying", available: "0.8.0" }), "darwin").kind).toBe("progress");
});
