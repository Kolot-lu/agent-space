import os from "os";
import { Text, View, effect } from "nsh";
import type { DaemonClient } from "../../../api";
import type { Project } from "../../../generated";
import { Banner, Button } from "../../../ui";
import { defaultPickFiles, defaultPickFolder } from "../data/pick-archive-paths";
import { SettingsPage } from "../settings-page";
import { createApplyController } from "./apply-controller";
import { ApplySheet } from "./apply-sheet";
import { createTemplatesController } from "./controller";
import { createTemplateExportController } from "./export-controller";
import { TemplateExportSheet } from "./export-sheet";
import { createTemplateImportController } from "./import-controller";
import { TemplateImportSheet } from "./import-sheet";
import { TemplateDetail } from "./template-detail";
import { TemplateGallery } from "./template-gallery";

export type TemplatesSettingsProps = {
  readonly client: DaemonClient;
  readonly projects?: readonly Project[] | null;
  readonly currentProject?: Project | null;
  /** Injected for tests and screenshots. */
  readonly pickFolder?: (title?: string) => Promise<string | null>;
  readonly pickFiles?: (title?: string) => Promise<readonly string[]>;
  readonly defaultFolder?: string;
};

/** Settings › Templates: gallery, detail, apply preview, export and import sheets. */
export function TemplatesSettings(props: TemplatesSettingsProps) {
  const getClient = () => props.client;
  const projects = () => props.projects ?? [];
  const currentProject = () => props.currentProject ?? null;
  const gallery = createTemplatesController(getClient);
  const apply = createApplyController({ getClient, projects, currentProject });
  const exporter = createTemplateExportController({
    getClient,
    currentProject,
    pickFolder: props.pickFolder ?? defaultPickFolder,
    defaultFolder: () => props.defaultFolder ?? `${os.homedir()}/Desktop`,
  });
  const importer = createTemplateImportController({
    getClient,
    pickFiles: props.pickFiles ?? defaultPickFiles,
    onImported: (id) => {
      void gallery.reload(id);
    },
  });

  effect(() => {
    // Start after this run: `reload` writes signals straight away.
    queueMicrotask(() => void gallery.reload());
  });

  return (
    <SettingsPage
      testID="templates-settings"
      title="Templates"
      titleTestID="templates-title"
      subtitle="Roles, models, rules, MCP servers and skills you can apply to a project in one step."
    >
      <View class="gap-4">
        <View class="flex-row flex-wrap items-center gap-2">
          <Button
            label="Export current project as template"
            icon="external"
            size="sm"
            testID="templates-export"
            onPress={() => exporter.show()}
          />
          <Button
            label="Import from git"
            icon="branch"
            size="sm"
            testID="templates-import-git"
            onPress={() => importer.show("git")}
          />
          <Button
            label="Import from file"
            icon="file"
            size="sm"
            testID="templates-import-file"
            onPress={() => importer.show("file")}
          />
        </View>
        <If when={gallery.error() != null}>
          <Banner tone="fail" testID="templates-error">
            <Text class="flex-1 text-[13px] text-foreground">{() => gallery.error() ?? ""}</Text>
          </Banner>
        </If>
        <View class="flex-row flex-wrap items-start gap-3.5">
          <TemplateGallery controller={gallery} />
          <TemplateDetail controller={gallery} onApply={(id, name) => void apply.open(id, name)} />
        </View>
      </View>
      <ApplySheet controller={apply} projects={projects} />
      <TemplateExportSheet controller={exporter} />
      <TemplateImportSheet controller={importer} />
    </SettingsPage>
  );
}
