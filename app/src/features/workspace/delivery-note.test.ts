import { expect, test } from "nsh/test";
import { deliveryNote } from "./delivery-note";

test("deliveryNote says whether the message reached the running turn or was queued", () => {
  expect(deliveryNote({ type: "steered" }, "api")).toBe("Sent to api's running turn");
  expect(
    deliveryNote({ type: "queued_for_turn", prompt: "p1", position: 2 }, "api"),
  ).toBe("Queued (#2) · sends when the turn ends");
  expect(deliveryNote({ type: "queued", position: 1 }, "api")).toBe(
    "Waiting for a free session slot (#1)",
  );
});

test("deliveryNote stays quiet for a plain send", () => {
  expect(deliveryNote({ type: "sent" }, "api")).toBeNull();
  expect(deliveryNote(undefined, "api")).toBeNull();
  expect(deliveryNote(null, "api")).toBeNull();
});
