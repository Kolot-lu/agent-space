import { Text, View } from "nsh";
import type { ToolCheck } from "../../generated";
import { Badge, Panel } from "../../ui";
import { gitRowState } from "./git-row-state";

export type GitToolRowProps = {
  readonly tool: ToolCheck | null;
  /** The Doctor check is still running: no answer yet is not "Not found". */
  readonly checking?: boolean;
  readonly testID?: string;
};

/**
 * Compact git status for first-run Tools (full GitCard is a later task).
 */
export function GitToolRow(props: GitToolRowProps) {
  const testID = props.testID ?? "git-tool-row";
  const state = () => gitRowState(props.tool, props.checking === true);
  const found = () => state() === "found";
  const version = () => props.tool?.version;
  const badge = () => {
    switch (state()) {
      case "found":
        return { status: "done", label: "Found" } as const;
      case "missing":
        return { status: "failed", label: "Not found" } as const;
      case "checking":
        return { status: "idle", label: "Checking…" } as const;
      default:
        return { status: "idle", label: "Unknown" } as const;
    }
  };
  return (
    <Panel testID={testID} class="p-3.5 gap-2">
      <View class="flex-row items-center gap-2">
        <Text class="text-[14px] leading-[18px] font-semibold text-foreground flex-1">
          git
        </Text>
        <Badge
          status={badge().status}
          label={badge().label}
          testID={`${testID}-badge`}
        />
      </View>
      <If when={found() && version() != null && version() !== ""}>
        <Text testID={`${testID}-version`} class="text-[13px] text-muted-foreground">
          {`Version ${version()}`}
        </Text>
      </If>
      <If when={state() === "missing"}>
        <Text class="text-[13px] leading-[18px] text-muted-foreground">
          Needed only for projects that use git. You can install it later.
        </Text>
      </If>
    </Panel>
  );
}
