import { expect, test } from "nsh/test";
import type { DaemonClient } from "../../../api";
import { wait } from "../../../api/fake-client";
import {
  SAMPLE_PROJECT_ID as PROJECT_ID,
  sampleProject,
} from "../../../api/sample-project";
import { createRemoveProjectController } from "./remove-project-controller";

const PROJECT = sampleProject({
  root: "/tmp/projects/shop-api",
});

function openRemoveController(args: {
  readonly onRemoved?: () => void;
  readonly deleteProject: (
    client: DaemonClient,
    id: string,
  ) => Promise<void>;
}) {
  const controller = createRemoveProjectController({
    client: {} as DaemonClient,
    getProject: () => PROJECT,
    onRemoved: args.onRemoved ?? (() => undefined),
    apis: { deleteProject: args.deleteProject },
  });
  controller.openSheet();
  return controller;
}

test("confirm calls deleteProject with the id and navigates on success", async () => {
  const deleted: string[] = [];
  let removed = false;
  const gate: { release: (() => void) | null } = { release: null };
  const controller = openRemoveController({
    onRemoved: () => {
      removed = true;
    },
    deleteProject: async (_client, id) => {
      deleted.push(id);
      await new Promise<void>((resolve) => {
        gate.release = resolve;
      });
    },
  });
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
  const controller = openRemoveController({
    onRemoved: () => {
      removed = true;
    },
    deleteProject: async () => {
      throw new Error("project is locked");
    },
  });
  await controller.confirmRemove();
  expect(controller.open()).toBe(true);
  expect(controller.error()).toBe("project is locked");
  expect(removed).toBe(false);
});

test("Cancel never calls the API", async () => {
  let calls = 0;
  const controller = openRemoveController({
    deleteProject: async () => {
      calls += 1;
    },
  });
  controller.closeSheet();
  await wait(10);
  expect(calls).toBe(0);
  expect(controller.open()).toBe(false);
});
