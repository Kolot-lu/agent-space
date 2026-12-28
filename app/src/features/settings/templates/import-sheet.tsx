import { Text, View } from "nsh";
import { Button, TextInput } from "../../../ui";
import {
  ArchiveDialog,
  ArchiveDialogFooter,
  ArchiveDialogTitle,
  ArchiveError,
  EXPORT_DIALOG_CLASS,
} from "../data/archive-dialog";
import type { TemplateImportController } from "./import-controller";

export type TemplateImportSheetProps = { readonly controller: TemplateImportController };

/** Import a template from a git repository or from a file. */
export function TemplateImportSheet(props: TemplateImportSheetProps) {
  const c = props.controller;
  const git = () => c.mode() === "git";
  return (
    <ArchiveDialog
      open={c.mode() != null}
      label={git() ? "Import template from git" : "Import template from file"}
      class={EXPORT_DIALOG_CLASS}
      onClose={() => c.close()}
    >
      <View testID="template-import-sheet">
        <ArchiveDialogTitle
          title={git() ? "Import from git" : "Import from file"}
          hint={
            git()
              ? "Reads template.kastemplate from a repository, cloned on the computer that runs Kolot Agent Space."
              : "Reads a .kastemplate file on the computer that runs Kolot Agent Space."
          }
        />
        <View class="px-[18px] pt-2.5 pb-4 gap-3">
          <ArchiveError id="template-import-error" message={c.error} />
          <If when={git()} else={<FileFields controller={c} />}>
            <View class="gap-3">
              <View class="gap-1.5">
                <Text class="text-[12px] text-fg-3">Repository URL</Text>
                <TextInput
                  value={c.url()}
                  testID="template-import-url"
                  accessibilityLabel="Repository URL"
                  placeholder="https://example.invalid/team/agent-templates.git"
                  onChange={(text) => c.url.set(text)}
                  onSubmit={() => {
                    void c.submit();
                  }}
                />
              </View>
              <View class="gap-1.5">
                <Text class="text-[12px] text-fg-3">Folder in the repository (optional)</Text>
                <TextInput
                  value={c.subPath()}
                  testID="template-import-subpath"
                  accessibilityLabel="Folder in the repository"
                  placeholder="templates/backend"
                  onChange={(text) => c.subPath.set(text)}
                />
              </View>
            </View>
          </If>
        </View>
        <ArchiveDialogFooter>
          <Button label="Cancel" testID="template-import-cancel" onPress={() => c.close()} />
          <Button
            label="Import"
            variant="primary"
            testID="template-import-submit"
            busy={c.busy()}
            onPress={() => {
              void c.submit();
            }}
          />
        </ArchiveDialogFooter>
      </View>
    </ArchiveDialog>
  );
}

function FileFields(props: TemplateImportSheetProps) {
  const c = props.controller;
  return (
    <View class="gap-1.5">
      <Text class="text-[12px] text-fg-3">Template file</Text>
      <View class="flex-row items-center gap-2">
        <TextInput
          value={c.filePath()}
          testID="template-import-path"
          accessibilityLabel="Template file path"
          placeholder="/path/to/setup.kastemplate"
          class="flex-1"
          onChange={(text) => c.filePath.set(text)}
          onSubmit={() => {
            void c.submit();
          }}
        />
        <Button
          label="Choose file…"
          icon="file"
          size="sm"
          testID="template-import-choose"
          onPress={() => {
            void c.chooseFile();
          }}
        />
      </View>
    </View>
  );
}
