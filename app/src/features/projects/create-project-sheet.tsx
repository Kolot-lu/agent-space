import { Scroll, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { Button } from "../../ui";
import type { ProjectSheetState } from "./create-project-state";
import { ChooseFolder } from "./new-project/choose-folder";
import { IdentityFields } from "./new-project/identity-fields";
import { ScanPanel } from "./new-project/scan-panel";

/**
 * New project dialog: choose a folder, review the scan, create.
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
      class="m-auto w-[600px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="projects-create-sheet">
        <Scroll class="max-h-[640px]" contentClass="gap-3 p-4 pb-2">
          <View class="gap-1">
            <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
              New project
            </Text>
            <Text class="text-[13px] leading-[18px] text-muted-foreground">
              Choose the folder with your code, or an empty folder for something new.
              Nothing is changed until you create the project.
            </Text>
          </View>

          <If when={sheet.phase().kind === "choose"}>
            <ChooseFolder
              busy={sheet.pickBusy()}
              onBrowse={() => {
                void sheet.browseFolder();
              }}
            />
          </If>

          <If when={sheet.phase().kind === "duplicate"}>
            {() => {
              const current = sheet.phase();
              if (current.kind !== "duplicate") {
                return null;
              }
              return (
                <View testID="projects-create-duplicate" class="gap-3">
                  <View class="gap-1 rounded-(--radius-panel) border border-border bg-muted/40 px-3 py-2.5">
                    <Text class="text-[13px] leading-[18px] text-foreground">
                      {`This folder is already the project ${current.project.name}`}
                    </Text>
                    <Text
                      testID="projects-create-path"
                      class="font-mono text-[12px] leading-[16px] text-muted-foreground"
                    >
                      {current.path}
                    </Text>
                  </View>
                  <Button
                    label="Open project"
                    variant="primary"
                    testID="projects-create-open-existing"
                    class="self-start"
                    onPress={sheet.openExisting}
                  />
                  <Button
                    label="Choose another folder"
                    variant="ghost"
                    testID="projects-create-change"
                    class="self-start"
                    onPress={sheet.changeFolder}
                  />
                </View>
              );
            }}
          </If>

          <If
            when={
              sheet.phase().kind !== "choose" && sheet.phase().kind !== "duplicate"
            }
          >
            {() => {
              const current = sheet.phase();
              const path =
                current.kind === "loading" ||
                current.kind === "error" ||
                current.kind === "ready"
                  ? current.path
                  : "";
              const scan = current.kind === "ready" ? current.scan : null;
              const scanKind = current.kind === "ready" ? current.scanKind : null;
              const error = current.kind === "error" ? current.message : null;
              return (
                <View class="gap-3">
                  <ScanPanel
                    path={path}
                    scan={scan}
                    scanKind={scanKind}
                    loading={current.kind === "loading"}
                    error={error}
                    createFirstCommitChosen={sheet.createFirstCommitChosen()}
                    firstCommitBranch={sheet.firstCommitBranch()}
                    disabled={sheet.createBusy() || sheet.pickBusy()}
                    onChangeFolder={sheet.changeFolder}
                    onCreateFirstCommit={sheet.chooseCreateFirstCommit}
                    onUndoFirstCommit={sheet.undoCreateFirstCommit}
                  />
                  <If when={current.kind === "ready"}>
                    <IdentityFields
                      name={sheet.draftName()}
                      description={sheet.draftDescription()}
                      coordinatorSetup={sheet.coordinatorSetup()}
                      disabled={sheet.createBusy()}
                      onNameChange={sheet.setName}
                      onDescriptionChange={sheet.setDescription}
                      onCoordinatorChange={sheet.setCoordinatorSetup}
                    />
                  </If>
                </View>
              );
            }}
          </If>

          <If when={sheet.createError() != null && sheet.createError() !== ""}>
            <Text testID="projects-create-error" class="text-[13px] text-destructive">
              {sheet.createError()}
            </Text>
          </If>
        </Scroll>

        <View class="flex-row justify-end gap-2 border-t border-border px-4 py-3">
          <Button
            label="Cancel"
            testID="projects-create-cancel"
            onPress={sheet.closeSheet}
            disabled={sheet.createBusy()}
          />
          <Button
            label={sheet.primaryLabel()}
            variant="primary"
            testID="projects-create-submit"
            onPress={() => {
              void sheet.submitCreate();
            }}
            disabled={!sheet.canSubmit()}
            busy={sheet.createBusy()}
          />
        </View>
      </View>
    </Dialog>
  );
}
