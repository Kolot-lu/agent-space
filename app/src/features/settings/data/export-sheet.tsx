import { Text, View } from "nsh";
import {
  Button,
  Checkbox,
  Icon,
  Panel,
  ProgressBar,
  TextInput,
  formatByteSize,
  displayHomePath,
} from "../../../ui";
import { ResolvedProjectIcon } from "../../projects/resolved-project-icon";
import {
  ArchiveDialog,
  ArchiveError,
  ArchiveDialogFooter,
  ArchiveDialogTitle,
  EXPORT_DIALOG_CLASS,
} from "./archive-dialog";
import { baseName, folderOf } from "./archive-format";
import type { ExportController } from "./export-controller";

export type ExportSheetProps = { readonly controller: ExportController };

/** Export sheet: choose projects, then live progress, then the written file. */
export function ExportSheet(props: ExportSheetProps) {
  const c = props.controller;
  return (
    <ArchiveDialog
      open={c.phase() !== "closed"}
      label="Export projects"
      class={EXPORT_DIALOG_CLASS}
      onClose={() => c.close()}
    >
      <View testID="export-sheet">
        <ArchiveDialogTitle
          title="Export projects"
          hint="Saves a .agentspace file you can import on another computer."
        />
        <If when={c.phase() === "choose"}>
          <ChooseStep controller={c} />
        </If>
        <If when={c.phase() === "progress"}>
          <ProgressStep controller={c} />
        </If>
        <If when={c.phase() === "done"}>
          <DoneStep controller={c} />
        </If>
      </View>
    </ArchiveDialog>
  );
}

function ChooseStep(props: ExportSheetProps) {
  const c = props.controller;
  const everyone = () =>
    c.projects().length > 0 && c.selected().size === c.projects().length;
  return (
    <View>
      <View class="px-[18px] pt-2.5 pb-4 gap-3">
        <ArchiveError id="export-error" message={c.error} />
        <Panel class="overflow-hidden" testID="export-projects">
          <View class="flex-row items-center gap-2.5 px-2.5 py-2 bg-surface-2">
            <Checkbox
              checked={everyone()}
              testID="export-all"
              accessibilityLabel="All projects"
              onChange={() => c.toggleAll()}
            >
              <Text class="flex-1 text-[13px] font-semibold text-foreground">All projects</Text>
            </Checkbox>
            <Text class="text-[12px] text-fg-3">{() => String(c.projects().length)}</Text>
          </View>
          <Each of={c.projects()}>
            {(project) => (
              <View class="flex-row items-center gap-2.5 px-2.5 py-2 border-t border-border">
                <Checkbox
                  checked={c.selected().has(project().id)}
                  testID={`export-project-${project().id}`}
                  accessibilityLabel={project().name}
                  onChange={() => c.toggleProject(project().id)}
                >
                  <View class="flex-row items-center gap-2.5">
                    <ResolvedProjectIcon project={project()} size={20} />
                    <Text class="text-[13px] font-semibold text-foreground">{project().name}</Text>
                  </View>
                </Checkbox>
              </View>
            )}
          </Each>
        </Panel>
        <View class="gap-2">
          <Checkbox
            checked={c.includeHistory()}
            testID="export-history"
            onChange={(on) => c.includeHistory.set(on)}
          >
            <View class="flex-1">
              <Text class="text-[13px] text-foreground">
                Include agent history <Text class="text-fg-3">(larger)</Text>
              </Text>
              <Text class="text-[12px] text-fg-3">Chats, reports and command output.</Text>
            </View>
          </Checkbox>
          <Checkbox
            checked={c.includeIndex()}
            testID="export-index"
            onChange={(on) => c.includeIndex.set(on)}
          >
            <View class="flex-1">
              <Text class="text-[13px] text-foreground">
                Include search index <Text class="text-fg-3">(larger, faster import)</Text>
              </Text>
              <Text class="text-[12px] text-fg-3">Otherwise it is rebuilt after import.</Text>
            </View>
          </Checkbox>
        </View>
        <Destination controller={c} />
        <View class="flex-row items-center gap-1.5 px-2.5 py-2 rounded-(--radius) bg-surface-2">
          <Icon name="key" size={12} color="muted-foreground" decorative />
          <Text class="flex-1 text-[12px] text-foreground">
            Secrets and logins are never exported.
          </Text>
        </View>
      </View>
      <ArchiveDialogFooter>
        <Button label="Cancel" testID="export-cancel" onPress={() => c.close()} />
        <Button
          label="Export…"
          variant="primary"
          testID="export-start"
          disabled={!c.canExport()}
          onPress={() => {
            void c.start();
          }}
        />
      </ArchiveDialogFooter>
    </View>
  );
}

/** The parts of an export controller the destination row reads. */
export type DestinationController = Pick<ExportController, "fileName" | "folder" | "chooseFolder">;

/** "Save as" name field plus folder chooser; shared by every export-to-file sheet. */
export function Destination(props: { readonly controller: DestinationController }) {
  const c = props.controller;
  return (
    <View class="gap-1.5">
      <Text class="text-[12px] text-fg-3">Save as</Text>
      <View class="flex-row items-center gap-2">
        <TextInput
          value={c.fileName()}
          testID="export-file-name"
          accessibilityLabel="File name"
          class="flex-1"
          onChange={(text) => c.fileName.set(text)}
        />
        <Button
          label="Choose folder…"
          icon="folder"
          size="sm"
          testID="export-choose-folder"
          onPress={() => {
            void c.chooseFolder();
          }}
        />
      </View>
      <Text testID="export-folder" class="text-[12px] font-mono text-fg-3">
        {() => displayHomePath(c.folder())}
      </Text>
    </View>
  );
}

function ProgressStep(props: ExportSheetProps) {
  const c = props.controller;
  const percent = () => c.progress()?.percent ?? 0;
  return (
    <View>
      <View testID="export-progress" class="px-[18px] pt-2.5 pb-[18px] gap-2.5">
        <View class="flex-row items-center gap-2">
          <Text class="flex-1 text-[13px] text-foreground">
            {() => {
              const p = c.progress();
              return p == null
                ? "Starting the export…"
                : `Exporting ${p.name} · project ${p.index} of ${p.total}`;
            }}
          </Text>
          <Text class="text-[13px] text-foreground">{() => `${percent()}%`}</Text>
        </View>
        <ProgressBar
          value={percent()}
          thick
          testID="export-bar"
          accessibilityLabel="Export progress"
        />
        <Text testID="export-detail" class="text-[12px] text-fg-3">
          {() => {
            const p = c.progress();
            return p == null
              ? ""
              : `${p.entity} · ${p.rows} rows · ${formatByteSize(p.bytes)} written`;
          }}
        </Text>
        <Text class="text-[12px] font-mono text-fg-3">{() => displayHomePath(c.targetPath())}</Text>
      </View>
      <ArchiveDialogFooter>
        <Button
          label={c.cancelling() ? "Cancelling…" : "Cancel export"}
          testID="export-cancel-run"
          disabled={c.cancelling()}
          onPress={() => {
            void c.cancel();
          }}
        />
      </ArchiveDialogFooter>
    </View>
  );
}

function DoneStep(props: ExportSheetProps) {
  const c = props.controller;
  const count = () => c.report()?.projects.length ?? 0;
  return (
    <View>
      <View testID="export-done" class="px-[18px] pt-2.5 pb-[18px] gap-2.5">
        <View class="flex-row items-center gap-2">
          <Icon name="check-circle" size={16} color="s-done" decorative />
          <Text class="text-[13px] font-semibold text-foreground">
            {() => `Exported ${count()} ${count() === 1 ? "project" : "projects"}`}
          </Text>
        </View>
        <Panel class="flex-row items-center gap-2.5 px-3 py-2.5 bg-surface-2">
          <Icon name="file" size={16} color="foreground" decorative />
          <View class="flex-1 min-w-0">
            <Text testID="export-file" class="text-[12px] font-mono text-foreground">
              {() => baseName(c.report()?.path ?? "")}
            </Text>
            <Text class="text-[12px] text-fg-3">
              {() =>
                `${formatByteSize(c.report()?.size_bytes ?? 0)} · ${displayHomePath(folderOf(c.report()?.path ?? ""))} · no secrets inside`}
            </Text>
          </View>
          <Button
            label={c.copied() ? "Copied" : "Copy path"}
            icon="file"
            size="sm"
            testID="export-copy-path"
            onPress={() => {
              void c.copyPath();
            }}
          />
        </Panel>
      </View>
      <ArchiveDialogFooter>
        <Button label="Done" variant="primary" testID="export-done-close" onPress={() => c.close()} />
      </ArchiveDialogFooter>
    </View>
  );
}
