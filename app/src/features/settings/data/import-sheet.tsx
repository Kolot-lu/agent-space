import { Text, View } from "nsh";
import {
  Button,
  LoadingIndicator,
  ProgressBar,
  TextInput,
  displayHomePath,
} from "../../../ui";
import {
  ArchiveDialog,
  ArchiveError,
  ArchiveDialogFooter,
  ArchiveDialogTitle,
  IMPORT_DIALOG_CLASS,
} from "./archive-dialog";
import type { ImportController } from "./import-controller";
import { ImportResult } from "./import-result";
import { ImportReview } from "./import-review";

export type ImportSheetProps = { readonly controller: ImportController };

/** Import sheet: pick a file, review the dry run, import with progress, read the report. */
export function ImportSheet(props: ImportSheetProps) {
  const c = props.controller;
  return (
    <ArchiveDialog
      open={c.phase() !== "closed"}
      label="Import projects"
      class={IMPORT_DIALOG_CLASS}
      onClose={() => c.close()}
    >
      <View testID="import-sheet">
        <ArchiveDialogTitle
          title="Import projects"
          hint={hintFor(c.phase())}
        />
        <If when={c.phase() === "pick"}>
          <PickStep controller={c} />
        </If>
        <If when={c.phase() === "review"}>
          <ImportReview controller={c} />
        </If>
        <If when={c.phase() === "progress"}>
          <ProgressStep controller={c} />
        </If>
        <If when={c.phase() === "result"}>
          <ImportResult controller={c} />
        </If>
      </View>
    </ArchiveDialog>
  );
}

function hintFor(phase: ImportController["phase"] extends () => infer P ? P : never): string {
  switch (phase) {
    case "review":
      return "Nothing changes until you press Import. The summary below is a dry run.";
    case "progress":
      return "Keep Kolot Agent Space open until this finishes.";
    case "result":
      return "Here is what changed on this computer.";
    default:
      return "Reads a .agentspace file exported on another computer.";
  }
}

function PickStep(props: ImportSheetProps) {
  const c = props.controller;
  return (
    <View>
      <View class="px-[18px] pt-2.5 pb-4 gap-3">
        <ArchiveError id="import-error" message={c.error} />
        <View class="gap-1.5">
          <Text class="text-[12px] text-fg-3">Archive file</Text>
          <View class="flex-row items-center gap-2">
            <TextInput
              value={c.path()}
              testID="import-path"
              accessibilityLabel="Archive path"
              placeholder="/path/to/file.agentspace"
              class="flex-1"
              onChange={(text) => c.setPath(text)}
              onSubmit={() => {
                void c.inspect();
              }}
            />
            <Button
              label="Choose file…"
              icon="file"
              size="sm"
              testID="import-choose-file"
              onPress={() => {
                void c.chooseFile();
              }}
            />
          </View>
          <Text class="text-[12px] text-fg-3">
            The file is read on the computer that runs Kolot Agent Space.
          </Text>
        </View>
        <If when={c.inspecting()}>
          <LoadingIndicator label="Reading the archive…" testID="import-inspecting" />
        </If>
      </View>
      <ArchiveDialogFooter>
        <Button label="Cancel" testID="import-cancel" onPress={() => c.close()} />
        <Button
          label="Read file"
          variant="primary"
          testID="import-inspect"
          disabled={c.path().trim() === "" || c.inspecting()}
          onPress={() => {
            void c.inspect();
          }}
        />
      </ArchiveDialogFooter>
    </View>
  );
}

function ProgressStep(props: ImportSheetProps) {
  const c = props.controller;
  const done = () => c.progress()?.done ?? 0;
  const total = () => c.progress()?.total ?? 0;
  const percent = () => (total() === 0 ? 0 : Math.round((done() / total()) * 100));
  return (
    <View testID="import-progress" class="px-[18px] pt-2.5 pb-[18px] gap-2.5">
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-[13px] text-foreground">
          {() =>
            done() >= total()
              ? "Finishing up…"
              : `Importing project ${done() + 1} of ${total()}`}
        </Text>
        <Text class="text-[13px] text-foreground">{() => `${percent()}%`}</Text>
      </View>
      <ProgressBar
        value={percent()}
        thick
        testID="import-bar"
        accessibilityLabel="Import progress"
      />
      <Text class="text-[12px] text-fg-3">
        {() => `Reading ${displayHomePath(c.path())}. A backup was made first.`}
      </Text>
    </View>
  );
}
