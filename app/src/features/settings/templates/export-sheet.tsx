import { Text, View } from "nsh";
import { Button, Icon, Panel, TextInput, displayHomePath } from "../../../ui";
import {
  ArchiveDialog,
  ArchiveDialogFooter,
  ArchiveDialogTitle,
  ArchiveError,
  EXPORT_DIALOG_CLASS,
} from "../data/archive-dialog";
import { baseName } from "../data/archive-format";
import { Destination } from "../data/export-sheet";
import type { TemplateExportController } from "./export-controller";

export type TemplateExportSheetProps = { readonly controller: TemplateExportController };

/** Export the current project's setup as a template file. */
export function TemplateExportSheet(props: TemplateExportSheetProps) {
  const c = props.controller;
  return (
    <ArchiveDialog
      open={c.open()}
      label="Export project as template"
      class={EXPORT_DIALOG_CLASS}
      onClose={() => c.close()}
    >
      <View testID="template-export-sheet">
        <ArchiveDialogTitle
          title="Export current project as template"
          hint={`Roles, models, rules, MCP servers and skills of ${c.projectName() || "this project"}. Secrets are never included.`}
        />
        <If when={c.savedPath() == null} else={<Saved controller={c} />}>
          <View>
            <View class="px-[18px] pt-2.5 pb-4 gap-3">
              <ArchiveError id="template-export-error" message={c.error} />
              <View class="gap-1.5">
                <Text class="text-[12px] text-fg-3">Name</Text>
                <TextInput
                  value={c.name()}
                  testID="template-export-name"
                  accessibilityLabel="Template name"
                  onChange={(text) => c.rename(text)}
                />
              </View>
              <View class="gap-1.5">
                <Text class="text-[12px] text-fg-3">Description</Text>
                <TextInput
                  value={c.description()}
                  testID="template-export-description"
                  accessibilityLabel="Template description"
                  placeholder="What this setup is good for"
                  onChange={(text) => c.description.set(text)}
                />
              </View>
              <Destination controller={c} />
            </View>
            <ArchiveDialogFooter>
              <Button label="Cancel" testID="template-export-cancel" onPress={() => c.close()} />
              <Button
                label="Export"
                variant="primary"
                testID="template-export-save"
                busy={c.busy()}
                disabled={!c.canSave()}
                onPress={() => {
                  void c.save();
                }}
              />
            </ArchiveDialogFooter>
          </View>
        </If>
      </View>
    </ArchiveDialog>
  );
}

function Saved(props: TemplateExportSheetProps) {
  const c = props.controller;
  return (
    <View>
      <View testID="template-export-done" class="px-[18px] pt-2.5 pb-[18px] gap-2.5">
        <Panel class="flex-row items-center gap-2.5 px-3 py-2.5 bg-surface-2">
          <Icon name="file" size={16} color="foreground" decorative />
          <View class="flex-1 min-w-0">
            <Text class="text-[12px] font-mono text-foreground">{() => baseName(c.savedPath() ?? "")}</Text>
            <Text class="text-[12px] text-fg-3">
              {() => `${displayHomePath(c.savedPath() ?? "")} · no secrets inside`}
            </Text>
          </View>
          <Button
            label={c.copied() ? "Copied" : "Copy path"}
            size="sm"
            testID="template-export-copy"
            onPress={() => {
              void c.copyPath();
            }}
          />
        </Panel>
      </View>
      <ArchiveDialogFooter>
        <Button label="Done" variant="primary" testID="template-export-done-close" onPress={() => c.close()} />
      </ArchiveDialogFooter>
    </View>
  );
}
