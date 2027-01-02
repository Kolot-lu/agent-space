import { expect, test } from "nsh/test";
import { openFeedHarness, texts } from "./feed-test-support";

test("picking a file shows a chip and send carries the attachment", async () => {
  const app = await openFeedHarness("./feed-attach-harness-entry.tsx", "Please add catalog search.");
  await app.press("id:feed-composer-attach");
  await app.waitUntil(() =>
    texts(app).some((text) => text.includes("checkout-notes.txt")),
  );
  await app.type("id:feed-composer", "see the notes");
  await app.press("id:feed-send");
  await app.waitUntil(() =>
    texts(app).some((text) =>
      text.includes("see the notes|11111111-aaaa-4111-8111-aaaaaaaaaaa2"),
    ),
  );
  expect(
    texts(app).some((text) =>
      text.includes("see the notes|11111111-aaaa-4111-8111-aaaaaaaaaaa2"),
    ),
  ).toBe(true);
});
