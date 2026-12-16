import { expect, test } from "nsh/test";
import { effect, signal } from "nsh";
import type { Event, Project } from "../../../generated";
import type { DaemonClient } from "../../../api";
import { createCoordinatorActions } from "./identity-coordinator-actions";
import type { IdentityFieldMarks } from "./identity-diff";
import type { EditorSignal } from "./identity-editor-signals";
import { createIdentitySaveStatus } from "./identity-save-status";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";

const BASE: Project = {
  id: PROJECT_ID,
  name: "demo",
  created_at: 1,
  root: "/tmp/demo",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

const UPDATED: Project = {
  ...BASE,
  name: "demo-renamed",
  description: "Set by coordinator",
  icon: { kind: "emoji", emoji: "🚀", color: "blue" },
};

test("coordinator identity event marks fields for Undo after project_saved", () => {
  const listeners: Array<(event: Event) => void> = [];
  const client = {
    subscribe: (handler: (event: Event) => void) => {
      listeners.push(handler);
      return () => undefined;
    },
  } as unknown as DaemonClient;
  const project = signal(BASE) as EditorSignal<Project>;
  const baseline = signal(BASE) as EditorSignal<Project>;
  const marks = signal<IdentityFieldMarks | null>(
    null,
  ) as EditorSignal<IdentityFieldMarks | null>;
  const actions = createCoordinatorActions({
    project,
    nameError: signal<string | null>(null) as EditorSignal<string | null>,
    descError: signal<string | null>(null) as EditorSignal<string | null>,
    iconError: signal<string | null>(null) as EditorSignal<string | null>,
    switchError: signal<string | null>(null) as EditorSignal<string | null>,
    marks,
    restored: signal(false) as EditorSignal<boolean>,
    baseline,
    client,
    getIconCache: () => undefined,
    applyProject: (next, fromCoordinator) => {
      project.set(next);
      if (!fromCoordinator) {
        baseline.set(next);
      }
    },
    loadImage: async () => undefined,
    saveStatus: createIdentitySaveStatus(),
  });
  effect(() => {
    actions.bindIdentityEvents();
  });
  expect(listeners.length).toBe(1);
  // Production order: ProjectSaved then ProjectIdentityChangedByCoordinator.
  listeners[0]!({ type: "project_saved", project: UPDATED });
  // project_saved must not reset the undo baseline here.
  expect(baseline()).toEqual(BASE);
  expect(marks()).toBe(null);
  listeners[0]!({
    type: "project_identity_changed_by_coordinator",
    project: UPDATED,
  });
  expect(project().name).toBe("demo-renamed");
  expect(project().description).toBe("Set by coordinator");
  expect(marks()?.name).toBe(true);
  expect(marks()?.description).toBe(true);
  expect(marks()?.icon).toBe(true);
  expect(baseline()).toEqual(BASE);
});
