import { expect, test } from "nsh/test";
import type { DaemonClient } from "../../../api";
import type { Project } from "../../../generated";
import { createRemoveProjectController } from "./remove-project-controller";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";

const PROJECT: Project = {
  id: PROJECT_ID,
  name: "shop-api",
  created_at: 1,
  root: "/Users/me/Projects/shop-api",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

test("confirm calls deleteProject with the id and navigates on success", async () => {
  const deleted: string[] = [];
  let removed = false;
  const gate: { release: (() => void) | null } = { release: null };
  const controller = createRemoveProjectController({
    client: {} as DaemonClient,
    getProject: () => PROJECT,
    onRemoved: () => {
      removed = true;
    },
    apis: {
      deleteProject: async (_client, id) => {
        deleted.push(id);
        await new Promise<void>((resolve) => {
          gate.release = resolve;
        });
      },
    },
  });
  controller.openSheet();
  expect(controller.open()).toBe(true);
  const pending = controller.confirmRemove();
  await wait(0);
  expect(controller.busy()).toBe(true);
  expect(gate.release).not.toBe(null);
  gate.release!();
  await pending;
  expect(deleted).toEqual([PROJECT_ID]);
  expect(controller.busy()).toBe(false);
  expect(controller.open()).toBe(false);
  expect(removed).toBe(true);
});

test("failure shows the error and keeps the sheet open", async () => {
  let removed = false;
  const controller = createRemoveProjectController({
    client: {} as DaemonClient,
    getProject: () => PROJECT,
    onRemoved: () => {
      removed = true;
    },
    apis: {
      deleteProject: async () => {
        throw new Error("project is locked");
      },
    },
  });
  controller.openSheet();
  await controller.confirmRemove();
  expect(controller.open()).toBe(true);
  expect(controller.error()).toBe("project is locked");
  expect(removed).toBe(false);
});

test("Cancel never calls the API", async () => {
  let calls = 0;
  const controller = createRemoveProjectController({
    client: {} as DaemonClient,
    getProject: () => PROJECT,
    onRemoved: () => undefined,
    apis: {
      deleteProject: async () => {
        calls += 1;
      },
    },
  });
  controller.openSheet();
  controller.closeSheet();
  await wait(10);
  expect(calls).toBe(0);
  expect(controller.open()).toBe(false);
});
