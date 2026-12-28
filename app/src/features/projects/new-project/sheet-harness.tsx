import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { FolderScan, Project } from "../../../generated";
import { createProjectSheetState } from "../create-project-state";
import { CreateProjectSheet } from "../create-project-sheet";
import type { CreateProjectApis } from "./create-sequence";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";
const REPO_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const SAMPLE_PROJECT: Project = {
  id: PROJECT_ID,
  name: "demo",
  created_at: 1,
  root: "/tmp/demo",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [
    { id: REPO_ID, name: "demo", path: "/tmp/demo", default_branch: "main" },
  ],
};

export type SheetHarnessOptions = {
  readonly folderPath?: string | null;
  readonly scan?: FolderScan;
  /**
   * Inspects `folderPath` shortly after the sheet opens, the way a folder chosen on
   * another device is applied; the sheet is not filled in up front.
   */
  readonly inspect?: (path: string) => Promise<FolderScan>;
  /** Another scan of the same folder, shown in place of the first. */
  readonly rescan?: FolderScan;
  readonly open?: boolean;
  readonly apis?: CreateProjectApis;
  readonly onLog?: (line: string) => void;
  /** Existing projects for duplicate-folder detection. */
  readonly existingProjects?: readonly Project[];
  readonly onOpenExisting?: (project: Project) => void;
};

/**
 * Headless New project sheet with injected inspect / create ports.
 */
export function mountCreateSheetHarness(options: SheetHarnessOptions = {}): void {
  function Harness() {
    const log = signal("idle");
    const folderPath = options.folderPath ?? null;
    const apis: CreateProjectApis = options.apis ?? {
      createProject: async (input) => {
        options.onLog?.(`create:${input.name}|${input.path}|${input.description ?? ""}`);
        log.set(`create:${input.name}|${input.path}`);
        return { ...SAMPLE_PROJECT, name: input.name, root: input.path };
      },
      createFirstCommit: async () => {
        options.onLog?.("createFirstCommit");
        log.set("createFirstCommit");
        return SAMPLE_PROJECT;
      },
      setProjectIsolation: async (_id, isolation) => {
        options.onLog?.(`isolation:${isolation}`);
        log.set(`isolation:${isolation}`);
        return { ...SAMPLE_PROJECT, isolation };
      },
      sendToCoordinator: async (_id, text) => {
        options.onLog?.(`send:${text}`);
        log.set(`send:${text.slice(0, 24)}`);
      },
    };
    const sheet = createProjectSheetState({
      apis,
      inspectFolder: options.inspect ?? (async (path) => {
        if (options.scan == null) {
          throw new Error("No scan fixture");
        }
        return { ...options.scan, root: path };
      }),
      pickFolder: async () => folderPath,
      existingProjects: () => options.existingProjects ?? [],
      onOpenExisting: (project) => {
        options.onOpenExisting?.(project);
        log.set(`open:${project.name}`);
      },
      onCreated: async (project, created) => {
        log.set(
          `created:${project.name}|feed:${created.openFeed}|err:${created.followUpError ?? ""}`,
        );
      },
    });
    if (options.open !== false) {
      sheet.openSheet();
      if (folderPath != null && options.scan != null) {
        sheet.seedReady(folderPath, { ...options.scan, root: folderPath });
        if (options.rescan != null) {
          const next = { ...options.rescan, root: folderPath };
          setTimeout(() => sheet.seedReady(folderPath, next), 300);
        }
      } else if (folderPath != null && options.inspect != null) {
        setTimeout(() => void sheet.applyFolder(folderPath), 200);
      }
    }
    return (
      <View class="flex-1 bg-background p-4">
        <Text testID="create-log">{log()}</Text>
        <CreateProjectSheet sheet={sheet} />
        <If when={options.open === false}>
          <View testID="open-sheet" role="button" onPress={sheet.openSheet}>
            <Text>Open</Text>
          </View>
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}

export const FIXTURE_GIT: FolderScan = {
  root: "/tmp/payments-gateway",
  root_is_repo: true,
  repos: [
    {
      path: "/tmp/payments-gateway",
      has_commits: true,
      default_branch: "main",
    },
  ],
  has_other_files: false,
};

export const FIXTURE_MULTI: FolderScan = {
  root: "/tmp/mobile-suite",
  root_is_repo: false,
  repos: [
    { path: "/tmp/mobile-suite/backend", has_commits: true, default_branch: "main" },
    {
      path: "/tmp/mobile-suite/frontend",
      has_commits: true,
      default_branch: "main",
    },
    { path: "/tmp/mobile-suite/ios", has_commits: true, default_branch: "develop" },
  ],
  has_other_files: true,
};

export const FIXTURE_NO_COMMITS: FolderScan = {
  root: "/tmp/new-idea",
  root_is_repo: true,
  repos: [{ path: "/tmp/new-idea", has_commits: false, default_branch: "main" }],
  has_other_files: false,
};

export const FIXTURE_PLAIN: FolderScan = {
  root: "/tmp/recipes-app",
  root_is_repo: false,
  repos: [],
  has_other_files: false,
};
