import { expect, test } from "nsh/test";
import {
  createDebouncedSave,
  createIdentitySaveStatus,
  IDENTITY_SAVE_DEBOUNCE_MS,
  SAVED_FADE_MS,
} from "./identity-save-status";

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

test("debounce sends one update for a burst of typing", async () => {
  let calls = 0;
  const debounced = createDebouncedSave(() => {
    calls += 1;
  }, 40);
  debounced.schedule();
  debounced.schedule();
  debounced.schedule();
  expect(calls).toBe(0);
  await wait(80);
  expect(calls).toBe(1);
});

test("flush runs immediately and cancels the pending timer", async () => {
  let calls = 0;
  const debounced = createDebouncedSave(() => {
    calls += 1;
  }, IDENTITY_SAVE_DEBOUNCE_MS);
  debounced.schedule();
  debounced.flush();
  expect(calls).toBe(1);
  await wait(50);
  expect(calls).toBe(1);
});

test("save status goes Saving then Saved then idle", async () => {
  const saveStatus = createIdentitySaveStatus(30);
  expect(saveStatus.status().kind).toBe("idle");
  const pending = saveStatus.runSave(async () => {
    await wait(20);
    return "ok";
  });
  expect(saveStatus.status().kind).toBe("saving");
  await pending;
  expect(saveStatus.status().kind).toBe("saved");
  await wait(50);
  expect(saveStatus.status().kind).toBe("idle");
});

test("save error keeps the message on the status signal", async () => {
  const saveStatus = createIdentitySaveStatus(SAVED_FADE_MS);
  let failed = false;
  try {
    await saveStatus.runSave(async () => {
      throw new Error("name is invalid");
    });
  } catch {
    failed = true;
  }
  expect(failed).toBe(true);
  const current = saveStatus.status();
  expect(current.kind).toBe("error");
  expect(current.message).toBe("name is invalid");
});
