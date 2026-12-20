import { Scroll, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import type { RuleExportFile, RuleFileFormat } from "../../generated";
import {
  Button,
  LoadingIndicator,
  SegmentedControl,
} from "../../ui";
import type { RulesController } from "./rules-controller";
import {
  EXPORT_NOTE,
  IMPORT_FORMATS,
} from "./rules-import-copy";

export type RulesExportViewProps = {
  readonly controller: RulesController;
};

/**
 * Export sheet: format choice, file previews and Copy.
 */
export function RulesExportView(props: RulesExportViewProps) {
  const controller = props.controller;
  return (
    <Dialog
      open={controller.exportOpen()}
      animation="fade"
      accessibilityLabel="Export rules"
      onOpenChange={({ open: next }) => {
        if (!next) {
          controller.closeExport();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[640px] max-w-[92%] max-h-[86%] rounded-(--radius-panel) bg-card border border-border shadow-lg"
    >
      <View testID="rules-export" class="gap-0">
        <View class="px-[18px] pt-4 pb-2.5 gap-2.5">
          <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
            Export rules
          </Text>
          <SegmentedControl
            testID="rules-export-tabs"
            accessibilityLabel="Export format"
            value={controller.exportFormat()}
            options={IMPORT_FORMATS.map((item) => ({
              value: item.id,
              label: item.label,
            }))}
            onChange={(value) =>
              void controller.setExportFormat(value as RuleFileFormat)
            }
          />
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            {EXPORT_NOTE}
          </Text>
        </View>
        <If when={controller.exportLoading()}>
          <View class="px-[18px] pb-3">
            <LoadingIndicator
              label="Rendering rules"
              testID="rules-export-loading"
            />
          </View>
        </If>
        <If when={controller.exportError() != null}>
          <Text
            testID="rules-export-error"
            class="px-[18px] pb-2 text-[12px] text-destructive"
          >
            {controller.exportError() ?? ""}
          </Text>
        </If>
        <If
          when={
            !controller.exportLoading() && controller.exportFiles().length > 0
          }
        >
          <Scroll
            testID="rules-export-files"
            class="mx-[18px] max-h-[420px]"
            contentClass="gap-3 pb-2"
          >
            <Each of={[...controller.exportFiles()]}>
              {(file) => (
                <ExportFileBlock
                  file={file()}
                  copied={controller.copiedPath() === file().path}
                  onCopy={() =>
                    void controller.copyExport(file().path, file().content)
                  }
                />
              )}
            </Each>
          </Scroll>
        </If>
        <View class="flex-row justify-end gap-2 px-[18px] py-3 mt-2 border-t border-border">
          <Button
            label="Close"
            testID="rules-export-close"
            onPress={() => controller.closeExport()}
          />
        </View>
      </View>
    </Dialog>
  );
}

function ExportFileBlock(props: {
  readonly file: RuleExportFile;
  readonly copied: boolean;
  readonly onCopy: () => void;
}) {
  return (
    <View
      testID={`rules-export-file-${props.file.path}`}
      class="border border-border rounded-(--radius-panel) overflow-hidden"
    >
      <View class="flex-row items-center gap-2 px-3 py-2 border-b border-border bg-surface-2">
        <Text class="flex-1 min-w-0 text-[12px] leading-[16px] font-mono text-foreground truncate">
          {props.file.path}
        </Text>
        <Button
          label={props.copied ? "Copied" : "Copy"}
          size="sm"
          testID={`rules-export-copy-${props.file.path}`}
          accessibilityLabel={`Copy ${props.file.path}`}
          onPress={props.onCopy}
        />
      </View>
      <Scroll class="max-h-[180px] px-3 py-2">
        <Text class="text-[12px] leading-[16px] font-mono text-foreground">
          {props.file.content}
        </Text>
      </Scroll>
    </View>
  );
}
