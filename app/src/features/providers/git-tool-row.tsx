import { Text, View } from "nsh";
import type { ToolCheck } from "../../generated";
import { Badge, Panel } from "../../ui";

export type GitToolRowProps = {
  readonly tool: ToolCheck | null;
  readonly testID?: string;
};

/**
 * Compact git status for first-run Tools (full GitCard is a later task).
 */
export function GitToolRow(props: GitToolRowProps) {
  const testID = props.testID ?? "git-tool-row";
  const tool = props.tool;
  const found = tool?.installed === true;
  const version = tool?.version;
  return (
    <Panel testID={testID} class="p-3.5 gap-2">
      <View class="flex-row items-center gap-2">
        <Text class="text-[14px] leading-[18px] font-semibold text-foreground flex-1">
          git
        </Text>
        <Badge
          status={found ? "done" : "failed"}
          label={found ? "Found" : "Not found"}
          testID={`${testID}-badge`}
        />
      </View>
      <If when={found && version != null && version !== ""}>
        <Text testID={`${testID}-version`} class="text-[13px] text-muted-foreground">
          {`Version ${version}`}
        </Text>
      </If>
      <If when={!found}>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          Needed only for projects that use git. You can install it later.
        </Text>
      </If>
    </Panel>
  );
}
