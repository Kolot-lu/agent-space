import { expect, test } from "nsh/test";
import { hasSecretMask, splitSecretMasks, wrapSecretMasks } from "./secret-mask";

test("splitSecretMasks keeps plain text around a chip", () => {
  expect(splitSecretMasks("use ‹secret: DATABASE_URL› now")).toEqual([
    { kind: "text", text: "use " },
    { kind: "secret", name: "DATABASE_URL" },
    { kind: "text", text: " now" },
  ]);
});

test("hasSecretMask is false for ordinary text", () => {
  expect(hasSecretMask("cargo test")).toBe(false);
  expect(hasSecretMask("‹secret: STRIPE_KEY›")).toBe(true);
});

test("wrapSecretMasks turns a mask into inline code", () => {
  expect(wrapSecretMasks("see ‹secret: STRIPE_KEY›")).toBe(
    "see `‹secret: STRIPE_KEY›`",
  );
});
