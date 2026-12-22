import { Text, View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_PROJECTS } from "../../projects/sample-projects";
import { DataSettings } from "./data-settings";
import { createDataSettingsController } from "./controller";
import { createArchiveFakeClient, type ArchiveFakeOptions } from "./archive-fake-client";
import {
  ARCHIVE_PATH,
  sampleArchivePreview,
  sampleExportReport,
  sampleImportReport,
} from "./archive-fixtures";
import { createExportController } from "./export-controller";
import { createImportController } from "./import-controller";
import { sampleBackupList } from "../../../../tests/data-settings-sample";

export type ArchiveHarnessView =
  | "page"
  | "page-inspect-fails"
  | "page-export-fails"
  | "page-replace-refused"
  | "export-choose"
  | "export-error"
  | "export-progress"
  | "export-done"
  | "import-pick"
  | "import-pick-error"
  | "import-review"
  | "import-review-error"
  | "import-progress"
  | "import-result"
  | "import-failed";

const FAKE_OPTIONS: Partial<Record<ArchiveHarnessView, ArchiveFakeOptions>> = {
  "page-inspect-fails": {
    inspectFails: "Archive refused: checksum mismatch in projects/p1/tasks.jsonl",
  },
  "page-export-fails": {
    exportFails: "/data/Desktop/agentspace-2026-12-18.agentspace already exists",
  },
  "page-replace-refused": { replaceRefused: true },
};

const FOLDER = "/data/Desktop";

/** Mounts Settings › Data with the archive sheets seeded to `view`. */
export function mountArchiveHarness(view: ArchiveHarnessView): void {
  function Harness() {
    const fake = createArchiveFakeClient(FAKE_OPTIONS[view]);
    const exporter = createExportController({
      getClient: () => fake.client,
      defaultFolder: () => FOLDER,
      pickFolder: async () => "/data/Documents",
      now: () => new Date(2026, 11, 18),
      writeClipboard: async () => undefined,
    });
    const importer = createImportController({
      getClient: () => fake.client,
      pickFolder: async () => "/code/landing-copy",
      pickFiles: async () => [ARCHIVE_PATH],
    });
    seed(view, exporter, importer);
    const data = createDataSettingsController({
      getClient: () => fake.client,
      reconnectDaemon: async () => undefined,
      nowMs: () => Date.parse("2026-12-18T15:00:00"),
    });
    data.seed(sampleBackupList());
    return (
      <View testID="archive-harness" class="flex-1 bg-background">
        <Text testID="archive-harness-log" class="absolute h-px w-px opacity-0">
          {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
        </Text>
        <If when={fake.ready()}>
          <DataSettings
            client={fake.client}
            reconnectDaemon={async () => undefined}
            controller={data}
            exportController={exporter}
            importController={importer}
          />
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

function seed(
  view: ArchiveHarnessView,
  exporter: ReturnType<typeof createExportController>,
  importer: ReturnType<typeof createImportController>,
): void {
  const projects = SAMPLE_PROJECTS.slice(0, 2);
  const preview = sampleArchivePreview();
  const exportSeed = { projects };
  switch (view) {
    case "export-choose":
      exporter.seed({ phase: "choose", ...exportSeed });
      break;
    case "export-error":
      exporter.seed({
        phase: "choose",
        ...exportSeed,
        error: "/data/Desktop/agentspace-2026-12-18.agentspace already exists",
      });
      break;
    case "export-progress":
      exporter.seed({
        phase: "progress",
        ...exportSeed,
        progress: {
          name: "landing",
          index: 2,
          total: 2,
          entity: "tasks.jsonl",
          rows: 38,
          bytes: 9 * 1024 * 1024,
          percent: 62,
        },
      });
      break;
    case "export-done":
      exporter.seed({ phase: "done", ...exportSeed, report: sampleExportReport() });
      break;
    case "import-pick":
      importer.seed({ phase: "pick" });
      break;
    case "import-pick-error":
      importer.seed({
        phase: "pick",
        path: "/data/broken.agentspace",
        error: "Archive refused: checksum mismatch in projects/p1/tasks.jsonl",
      });
      break;
    case "import-review":
      importer.seed({ phase: "review", path: ARCHIVE_PATH, preview });
      break;
    case "import-review-error":
      importer.seed({
        phase: "review",
        path: ARCHIVE_PATH,
        preview,
        error: "this archive was written by a newer app (format version 2)",
      });
      break;
    case "import-progress":
      importer.seed({
        phase: "progress",
        path: ARCHIVE_PATH,
        preview,
        progress: { done: 1, total: 2 },
      });
      break;
    case "import-result":
    case "import-failed":
      importer.seed({
        phase: "result",
        path: ARCHIVE_PATH,
        preview,
        report: sampleImportReport(view === "import-failed"),
      });
      break;
    default:
      break;
  }
}
