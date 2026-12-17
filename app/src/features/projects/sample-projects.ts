import { join } from "path";
import os from "os";
import type { IsolationMode, Project, ProjectIcon, ProjectRepo } from "../../generated";

/** Tiny orange PNG used as a fixture image icon (1×1). */
export const SAMPLE_ICON_PNG_DATA_URL =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

const SAMPLE_CODE_ROOT = join(os.homedir(), "code");

type SampleProjectInput = {
  readonly id: string;
  readonly name: string;
  readonly created_at: number;
  readonly root: string;
  readonly description: string;
  readonly icon: ProjectIcon;
  readonly isolation?: IsolationMode;
  readonly coordinator_can_edit_identity?: boolean;
  readonly repoIds: readonly string[];
  readonly extraRoots?: Readonly<Record<string, string>>;
};

function sampleRepo(id: string, path: string, name = "main"): ProjectRepo {
  return { id, name, path, default_branch: "main" };
}

function sampleProject(input: SampleProjectInput): Project {
  const [primaryId, ...restIds] = input.repoIds;
  const repos: ProjectRepo[] = [
    sampleRepo(primaryId!, input.root),
    ...restIds.map((id) =>
      sampleRepo(id, input.extraRoots?.[id] ?? `${input.root}-${id.slice(0, 4)}`, "docs"),
    ),
  ];
  return {
    id: input.id,
    name: input.name,
    created_at: input.created_at,
    root: input.root,
    description: input.description,
    icon: input.icon,
    isolation: input.isolation ?? "worktrees",
    coordinator_can_edit_identity: input.coordinator_can_edit_identity ?? true,
    repos,
  };
}

/**
 * Fixture projects for headless UI tests (no daemon).
 * Covers monogram, emoji and image icons plus a long description.
 */
export const SAMPLE_PROJECTS: readonly Project[] = [
  sampleProject({
    id: "11111111-1111-4111-8111-111111111111",
    name: "shop-api",
    created_at: 1_700_000_000_000,
    root: join(SAMPLE_CODE_ROOT, "shop-api"),
    description: "Orders, payments and inventory API for the web shop.",
    icon: { kind: "emoji", emoji: "🛒", color: "green" },
    repoIds: ["aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"],
  }),
  sampleProject({
    id: "22222222-2222-4222-8222-222222222222",
    name: "landing",
    created_at: 1_700_100_000_000,
    root: join(SAMPLE_CODE_ROOT, "landing"),
    description:
      "Marketing site with pricing and signup pages, plus a very long description that should ellipsize in the table and wrap to two lines in the grid card view.",
    icon: { kind: "image", url: "kas-data://projects/landing/icon.png" },
    repoIds: ["bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"],
  }),
  sampleProject({
    id: "33333333-3333-4333-8333-333333333333",
    name: "agent-space",
    created_at: 1_700_200_000_000,
    root: join(SAMPLE_CODE_ROOT, "agent-space"),
    description: "Desktop app that runs teams of AI coding agents.",
    icon: { kind: "monogram" },
    isolation: "in_place",
    coordinator_can_edit_identity: false,
    repoIds: [
      "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
      "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
    ],
    extraRoots: {
      "dddddddd-dddd-4ddd-8ddd-dddddddddddd": join(SAMPLE_CODE_ROOT, "agent-space-docs"),
    },
  }),
];

/** Image data for the landing fixture. */
export const SAMPLE_IMAGE_DATA_BY_ID: Readonly<Record<string, string>> = {
  "22222222-2222-4222-8222-222222222222": SAMPLE_ICON_PNG_DATA_URL,
};
