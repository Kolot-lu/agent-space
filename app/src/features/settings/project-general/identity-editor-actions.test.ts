import { expect, test } from "nsh/test";
import { signal } from "nsh";
import type { Command, IconColor, Outcome, Project } from "../../../generated";
import type { DaemonClient } from "../../../api";
import { createIdentityEditor } from "./identity-editor-controller";
import { createIconActions, DEFAULT_EMOJI } from "./identity-icon-actions";
import { createTextActions } from "./identity-text-actions";
import { createIdentitySaveStatus } from "./identity-save-status";
import type { IdentityFieldMarks } from "./identity-diff";
import type { EditorSignal } from "./identity-editor-signals";
import type { IconEditorMode } from "./identity-icon-editor";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";

const BASE: Project = {
  id: PROJECT_ID,
  name: "shop-api",
  created_at: 1,
  root: "/tmp/shop-api",
  description: "Orders",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function mockClient(project: Project): {
  client: DaemonClient;
  commands: Command[];
} {
  const commands: Command[] = [];
  let stored = { ...project };
  const client = {
    request: async (command: Command): Promise<Outcome> => {
      commands.push(command);
      if (command.type !== "update_project") {
        throw new Error(`unexpected ${command.type}`);
      }
      const next = { ...stored };
      if (command.name != null) {
        next.name = command.name;
      }
      if (command.description !== undefined) {
        next.description = command.description ?? undefined;
      }
      if (command.icon != null) {
        next.icon =
          command.icon.kind === "emoji"
            ? {
                kind: "emoji",
                emoji: command.icon.emoji,
                color: command.icon.color,
              }
            : { kind: "monogram" };
      }
      stored = next;
      return { status: "success", output: { type: "project", project: next } };
    },
    subscribe: () => () => undefined,
  } as unknown as DaemonClient;
  return { client, commands };
}

test("invalid empty name sends nothing", async () => {
  const { client, commands } = mockClient(BASE);
  const editor = createIdentityEditor({
    client,
    initial: BASE,
    getIconCache: () => undefined,
    pickImage: async () => null,
    getPropsProject: () => BASE,
  });
  editor.onNameChange("   ");
  editor.onNameCommit();
  await wait(20);
  expect(commands.length).toBe(0);
  expect(editor.nameDraft()).toBe("shop-api");
});

test("emoji mode with empty field and swatch saves default emoji once", async () => {
  const { client, commands } = mockClient(BASE);
  const project = signal(BASE) as EditorSignal<Project>;
  const emojiDraft = signal("") as EditorSignal<string>;
  const colorDraft = signal<IconColor>("green") as EditorSignal<IconColor>;
  const mode = signal<IconEditorMode>("emoji") as EditorSignal<IconEditorMode>;
  const icons = createIconActions({
    project,
    nameDraft: signal(BASE.name) as EditorSignal<string>,
    descDraft: signal(BASE.description ?? "") as EditorSignal<string>,
    emojiDraft,
    colorDraft,
    mode,
    imageData: signal<string | null>(null) as EditorSignal<string | null>,
    nameError: signal<string | null>(null) as EditorSignal<string | null>,
    descError: signal<string | null>(null) as EditorSignal<string | null>,
    iconError: signal<string | null>(null) as EditorSignal<string | null>,
    switchError: signal<string | null>(null) as EditorSignal<string | null>,
    marks: signal<IdentityFieldMarks | null>(
      null,
    ) as EditorSignal<IdentityFieldMarks | null>,
    restored: signal(false) as EditorSignal<boolean>,
    baseline: signal(BASE) as EditorSignal<Project>,
    client,
    pickImage: async () => null,
    getIconCache: () => undefined,
    applyProject: (next) => {
      project.set(next);
    },
    clearMark: () => undefined,
    saveStatus: createIdentitySaveStatus(),
  });
  colorDraft.set("blue");
  await icons.saveEmojiIcon();
  expect(emojiDraft()).toBe(DEFAULT_EMOJI);
  expect(commands.length).toBe(1);
  const sent = commands[0]!;
  expect(sent.type).toBe("update_project");
  if (sent.type === "update_project") {
    expect(sent.icon).toEqual({
      kind: "emoji",
      emoji: DEFAULT_EMOJI,
      color: "blue",
    });
  }
});

test("text actions refuse overlong description without a request", async () => {
  const { client, commands } = mockClient(BASE);
  const project = signal(BASE) as EditorSignal<Project>;
  await createTextActions({
    project,
    nameDraft: signal(BASE.name) as EditorSignal<string>,
    descDraft: signal("x".repeat(141)) as EditorSignal<string>,
    nameError: signal<string | null>(null) as EditorSignal<string | null>,
    descError: signal<string | null>(null) as EditorSignal<string | null>,
    client,
    applyProject: (next) => {
      project.set(next);
    },
    clearMark: () => undefined,
    saveStatus: createIdentitySaveStatus(),
  }).saveDescription();
  expect(commands.length).toBe(0);
});
