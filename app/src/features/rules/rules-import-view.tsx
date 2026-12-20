import { List, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import type { RuleFileFormat, RuleImportCandidate } from "../../generated";
import {
  Button,
  EmptyState,
  LoadingIndicator,
  SegmentedControl,
  SelectField,
} from "../../ui";
import type { RulesController } from "./rules-controller";
import {
  IMPORT_EMPTY,
  IMPORT_EMPTY_HINT,
  IMPORT_NOTE,
  candidateKey,
  duplicatesSkipped,
  formatLabel,
  formatsInSources,
  importFooterLine,
  importListHeight,
  sourceMeta,
  sourcesOfFormat,
} from "./rules-import-copy";
import { RulesImportRow } from "./rules-import-row";

export type RulesImportViewProps = {
  readonly controller: RulesController;
};

/**
 * Import sheet: source tabs, candidate review, Import selected.
 */
export function RulesImportView(props: RulesImportViewProps) {
  const controller = props.controller;
  const sources = () => controller.importSources();
  const formats = () =>
    formatsInSources(sources()).map((id) => ({
      value: id,
      label: formatLabel(id),
    }));
  const files = () => sourcesOfFormat(sources(), controller.importFormat());
  const current = () =>
    sources().find((source) => source.path === controller.importPath());
  const selectedCount = () => controller.importSelected().size;
  const skipped = () =>
    duplicatesSkipped(
      controller.importPath(),
      controller.importCandidates(),
      controller.importSelected(),
    );
  return (
    <Dialog
      open={controller.importOpen()}
      animation="fade"
      accessibilityLabel="Import rules"
      onOpenChange={({ open: next }) => {
        if (!next) {
          controller.closeImport();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[760px] max-w-[92%] max-h-[86%] rounded-(--radius-panel) bg-card border border-border shadow-lg"
    >
      <View testID="rules-import" class="gap-0">
        <View class="px-[18px] pt-4 pb-2.5 gap-2.5">
          <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
            Import rules
          </Text>
          <If when={controller.importLoading() && sources().length === 0}>
            <LoadingIndicator
              label="Loading import sources"
              testID="rules-import-loading"
            />
          </If>
          <If
            when={
              !controller.importLoading() &&
              sources().length === 0 &&
              controller.importError() == null
            }
          >
            <EmptyState
              testID="rules-import-empty"
              title={IMPORT_EMPTY}
              description={IMPORT_EMPTY_HINT}
              class="py-6"
            />
          </If>
          <If when={sources().length > 0}>
            <View class="flex-row items-center gap-2.5 flex-wrap">
              <SegmentedControl
                testID="rules-import-tabs"
                accessibilityLabel="Import source"
                value={controller.importFormat()}
                options={formats()}
                onChange={(value) =>
                  void controller.setImportFormat(value as RuleFileFormat)
                }
              />
              <If when={current()}>
                {(source) => (
                  <Text class="text-[12px] leading-[16px] font-mono text-fg-3">
                    {sourceMeta(source())}
                  </Text>
                )}
              </If>
            </View>
            <If when={files().length > 1}>
              <SelectField
                testID="rules-import-file"
                label="File"
                value={
                  controller.importPath() === ""
                    ? null
                    : controller.importPath()
                }
                options={files().map((file) => ({
                  value: file.path,
                  label: file.path,
                }))}
                onChange={(value) => void controller.setImportPath(value)}
              />
            </If>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              {IMPORT_NOTE}
            </Text>
            <View class="flex-row items-center gap-2">
              <Button
                label="Select all"
                size="sm"
                testID="rules-import-all"
                onPress={() => controller.selectAllImport()}
              />
              <Button
                label="Select none"
                size="sm"
                testID="rules-import-none"
                onPress={() => controller.selectNoneImport()}
              />
            </View>
          </If>
        </View>
        <If when={controller.importLoading() && sources().length > 0}>
          <View class="px-[18px] pb-3">
            <LoadingIndicator
              label="Splitting rules"
              testID="rules-import-preview-loading"
            />
          </View>
        </If>
        <If
          when={
            sources().length > 0 &&
            controller.importCandidates().length > 0 &&
            !controller.importLoading()
          }
        >
          <View class="mx-[18px] border border-border rounded-(--radius-panel) overflow-hidden">
            <List
              each={[...controller.importCandidates()]}
              keyExtractor={(candidate: RuleImportCandidate, index: number) =>
                candidateKey(controller.importPath(), candidate, index)
              }
              estimatedItemSize={56}
              testID="rules-import-list"
              class="w-full"
              style={{
                height: importListHeight(controller.importCandidates()),
              }}
              accessibilityLabel="Import candidates"
            >
              {(candidate, index) => {
                const key = () =>
                  candidateKey(
                    controller.importPath(),
                    candidate(),
                    index(),
                  );
                return (
                  <RulesImportRow
                    path={controller.importPath()}
                    candidate={candidate()}
                    index={index()}
                    checked={controller.importSelected().has(key())}
                    expanded={controller.importExpanded().has(key())}
                    nodes={controller.nodes()}
                    onToggle={() => controller.toggleImport(key())}
                    onExpand={() => controller.toggleExpand(key())}
                  />
                );
              }}
            </List>
          </View>
        </If>
        <If when={controller.importError() != null}>
          <Text
            testID="rules-import-error"
            class="px-[18px] pt-2 text-[12px] text-destructive"
          >
            {controller.importError() ?? ""}
          </Text>
        </If>
        <View class="flex-row items-center gap-2 px-[18px] py-3 mt-2 border-t border-border">
          <Text
            testID="rules-import-footer"
            class="flex-1 text-[12px] leading-[16px] text-muted-foreground"
          >
            {sources().length === 0
              ? ""
              : importFooterLine(
                  selectedCount(),
                  controller.importCandidates().length,
                  skipped(),
                )}
          </Text>
          <Button
            label="Cancel"
            testID="rules-import-cancel"
            onPress={() => controller.closeImport()}
          />
          <If when={sources().length > 0}>
            <Button
              label={`Import selected (${selectedCount()})`}
              variant="primary"
              testID="rules-import-submit"
              busy={controller.transferBusy()}
              disabled={selectedCount() === 0 || controller.importLoading()}
              onPress={() => void controller.submitImport()}
            />
          </If>
        </View>
      </View>
    </Dialog>
  );
}
