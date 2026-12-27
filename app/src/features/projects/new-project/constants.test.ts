import { expect, test } from "nsh/test";
import {
  COORDINATOR_SETUP_MESSAGE_ASK,
  COORDINATOR_SETUP_MESSAGE_EDIT,
  coordinatorSetupMessage,
} from "./constants";

test("setup message sets identity when the coordinator may edit", () => {
  const message = coordinatorSetupMessage(true);
  expect(message).toBe(COORDINATOR_SETUP_MESSAGE_EDIT);
  expect(message.includes("update_project")).toBe(true);
  expect(message.includes("set_role_model")).toBe(true);
  expect(message.includes("get_model_settings")).toBe(true);
  expect(message.includes("reply with a first plan")).toBe(true);
  expect(message.includes("leave provider/model")).toBe(false);
  expect(message.includes("Ask before")).toBe(false);
});

test("setup message asks first when identity edit is off", () => {
  const message = coordinatorSetupMessage(false);
  expect(message).toBe(COORDINATOR_SETUP_MESSAGE_ASK);
  expect(message.includes("Ask before each change")).toBe(true);
});

test("both setup messages ask for repository access and the whole onboarding note", () => {
  for (const message of [COORDINATOR_SETUP_MESSAGE_EDIT, COORDINATOR_SETUP_MESSAGE_ASK]) {
    expect(message).toContain("set_repo_access");
    expect(message).toContain("propose_settings_change");
    expect(message).toContain("onboarding note in full");
  }
});
