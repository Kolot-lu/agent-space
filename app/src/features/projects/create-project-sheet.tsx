import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { Button, TextInput } from "../../ui";
import type { ProjectSheetState } from "./create-project-state";

/**
 * New project dialog: folder picker + name.
 */
export function CreateProjectSheet(props: { readonly sheet: ProjectSheetState }) {
  const sheet = props.sheet;
  return (
    <Dialog
      open={sheet.sheetOpen()}
      animation="fade"
      accessibilityLabel="New project"
      onOpenChange={({ open }) => {
        if (!open) {
          sheet.closeSheet();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[560px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="projects-create-sheet" class="gap-3 p-4">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">New project</Text>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          A project is a git folder. Agents work in their own worktrees and branches.
        </Text>

        <View class="gap-1.5">
          <Text class="text-[12px] font-medium text-muted-foreground">Folder</Text>
          <View class="flex-row gap-2 items-center">
            <TextInput
              testID="projects-create-path"
              value={sheet.draftPath()}
              onChange={(value) => sheet.draftPath.set(value)}
              placeholder="Choose a git folder"
              class="flex-1 min-w-0"
              accessibilityLabel="Folder path"
            />
            <Button
              label="Browse"
              testID="projects-create-browse"
              onPress={() => void sheet.browseFolder()}
              disabled={sheet.createBusy() || sheet.pickBusy()}
              busy={sheet.pickBusy()}
            />
          </View>
        </View>

        <View class="gap-1.5">
          <Text class="text-[12px] font-medium text-muted-foreground">Name</Text>
          <TextInput
            testID="projects-create-name"
            value={sheet.draftName()}
            onChange={(value) => sheet.draftName.set(value)}
            placeholder="Project name"
            accessibilityLabel="Project name"
          />
        </View>

        <If when={sheet.createError() != null && sheet.createError() !== ""}>
          <Text testID="projects-create-error" class="text-[13px] text-destructive">
            {sheet.createError()}
          </Text>
        </If>

        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID="projects-create-cancel"
            onPress={sheet.closeSheet}
            disabled={sheet.createBusy()}
          />
          <Button
            label="Create project"
            variant="primary"
            testID="projects-create-submit"
            onPress={() => void sheet.submitCreate()}
            disabled={sheet.createBusy() || sheet.pickBusy()}
            busy={sheet.createBusy()}
          />
        </View>
      </View>
    </Dialog>
  );
}
