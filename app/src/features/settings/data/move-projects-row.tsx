import os from "os";
import { Text, View, cleanup } from "nsh";
import type { DaemonClient } from "../../../api";
import { Button } from "../../../ui";
import {
  createExportController,
  type ExportController,
} from "./export-controller";
import { ExportSheet } from "./export-sheet";
import {
  createImportController,
  type ImportController,
} from "./import-controller";
import { ImportSheet } from "./import-sheet";
import { defaultPickFiles, defaultPickFolder } from "./pick-archive-paths";

export type MoveProjectsRowProps = {
  readonly onExport: () => void;
  readonly onImport: () => void;
};

/** "Move projects" strip at the bottom of the Backups panel. */
export function MoveProjectsRow(props: MoveProjectsRowProps) {
  return (
    <View
      testID="data-move-projects"
      class="flex-row flex-wrap items-center gap-2 pt-3 border-t border-border"
    >
      <View class="flex-1 min-w-[260px] gap-0.5">
        <Text class="text-[13px] font-medium text-foreground">Move projects</Text>
        <Text class="text-[12px] text-fg-3">
          Export to a .agentspace file and import it on another computer.
        </Text>
      </View>
      <Button
        label="Export projects…"
        icon="arrow-right"
        testID="data-export-open"
        onPress={props.onExport}
      />
      <Button
        label="Import…"
        icon="arrow-right"
        testID="data-import-open"
        onPress={props.onImport}
      />
    </View>
  );
}

export type MoveProjectsProps = {
  readonly client: DaemonClient;
  /** Injected controllers for tests and screenshots. */
  readonly exportController?: ExportController;
  readonly importController?: ImportController;
};

/** The "Move projects" row with its Export and Import sheets. */
export function MoveProjects(props: MoveProjectsProps) {
  const exporter =
    props.exportController ??
    createExportController({
      getClient: () => props.client,
      pickFolder: defaultPickFolder,
      defaultFolder: () => `${os.homedir()}/Desktop`,
    });
  const importer =
    props.importController ??
    createImportController({
      getClient: () => props.client,
      pickFolder: defaultPickFolder,
      pickFiles: defaultPickFiles,
    });
  cleanup(() => {
    exporter.dispose();
    importer.dispose();
  });
  return (
    <>
      <MoveProjectsRow
        onExport={() => {
          void exporter.open();
        }}
        onImport={() => importer.open()}
      />
      <ExportSheet controller={exporter} />
      <ImportSheet controller={importer} />
    </>
  );
}
