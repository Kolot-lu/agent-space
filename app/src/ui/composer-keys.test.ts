import { expect, test } from "nsh/test";
import { composerKeyAction } from "./composer-keys";

test("composerKeyAction sends on Enter when not composing", () => {
  expect(
    composerKeyAction({ key: "Enter", shiftKey: false, composing: false }),
  ).toBe("send");
});

test("composerKeyAction inserts a newline on Shift+Enter", () => {
  expect(
    composerKeyAction({ key: "Enter", shiftKey: true, composing: false }),
  ).toBe("newline");
});

test("composerKeyAction ignores Enter while IME is composing", () => {
  expect(
    composerKeyAction({ key: "Enter", shiftKey: false, composing: true }),
  ).toBe("none");
  expect(
    composerKeyAction({ key: "Enter", shiftKey: true, composing: true }),
  ).toBe("none");
});

test("composerKeyAction ignores other keys", () => {
  expect(
    composerKeyAction({ key: "a", shiftKey: false, composing: false }),
  ).toBe("none");
  expect(
    composerKeyAction({ key: "Backspace", shiftKey: false, composing: false }),
  ).toBe("none");
});
