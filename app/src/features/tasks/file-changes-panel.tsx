import { Text, View } from "nsh";
import type { FileChange } from "../../generated";
import { Panel } from "../../ui";
import { countLabel } from "./plural";
import { sumDiffTotals } from "./review-diff-stats";

export type FileChangesPanelProps = {
  readonly files: readonly FileChange[];
  readonly conflicts?: readonly string[];
  readonly testID?: string;
  readonly emptyText?: string;
};

/**
 * Changed-files list with header totals. Shared by Review and Checkpoints.
 */
export function FileChangesPanel(props: FileChangesPanelProps) {
  const files = props.files;
  const totals = sumDiffTotals(files);
  const empty = files.length === 0;
  const conflictSet = new Set(props.conflicts ?? []);
  const panelId = props.testID ?? "file-changes-panel";
  return (
    <View class="gap-2">
      <If when={empty && props.emptyText != null}>
        <Text
          testID={`${panelId}-empty`}
          class="text-[13px] leading-[18px] text-muted-foreground"
        >
          {props.emptyText}
        </Text>
      </If>
      <If when={!empty}>
        <Panel class="overflow-hidden" testID={panelId}>
          <View class="flex-row px-3 py-1.5 border-b border-line bg-surface-2">
            <Text class="flex-1 text-[12px] font-semibold text-foreground">
              {`${countLabel(files.length, "file", "files")} changed`}
            </Text>
            <Text class="text-[12px] font-mono">
              <Text class="text-add">{`+${totals.added}`}</Text>
              <Text class="text-muted-foreground"> </Text>
              <Text class="text-del">{`−${totals.removed}`}</Text>
            </Text>
          </View>
          <View class="flex-col">
            <Each of={files} key={(f: FileChange) => f.path}>
              {(file) => (
                <FileRow
                  file={file()}
                  conflict={conflictSet.has(file().path)}
                />
              )}
            </Each>
          </View>
        </Panel>
      </If>
    </View>
  );
}

function FileRow(props: {
  readonly file: FileChange;
  readonly conflict: boolean;
}) {
  const file = props.file;
  const pathClass = props.conflict
    ? "flex-1 font-mono text-[12px] leading-[17px] text-destructive"
    : "flex-1 font-mono text-[12px] leading-[17px] text-foreground";
  return (
    <View class="flex-row items-center px-3 py-1.5 border-b border-line last:border-b-0">
      <Text class={pathClass}>{file.path}</Text>
      <If when={props.conflict}>
        <Text
          testID="review-file-conflict"
          class="text-[11px] text-destructive mr-2"
        >
          conflict
        </Text>
      </If>
      <If when={file.binary}>
        <Text
          testID="review-file-binary"
          class="text-[11px] text-muted-foreground"
        >
          binary
        </Text>
      </If>
      <If when={!file.binary}>
        <Text class="font-mono text-[12px]">
          <If when={file.added > 0}>
            <Text class="text-add">{`+${file.added}`}</Text>
          </If>
          <If when={file.added > 0 && file.removed > 0}>
            <Text class="text-muted-foreground"> </Text>
          </If>
          <If when={file.removed > 0}>
            <Text class="text-del">{`−${file.removed}`}</Text>
          </If>
        </Text>
      </If>
    </View>
  );
}
