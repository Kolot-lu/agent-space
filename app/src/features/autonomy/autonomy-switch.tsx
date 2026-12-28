import { Text, View } from "nsh";
import { watchLink, type DaemonClient } from "../../api";
import type { AutonomyMode, Project } from "../../generated";
import { SegmentedControl } from "../../ui";
import { bindProjectAutonomy } from "./autonomy-bind";
import {
  AUTONOMY_MODES,
  autonomyModeDescription,
  autonomyModeLabel,
} from "./autonomy-copy";

export type AutonomySwitchProps = {
  readonly project: Project | null | undefined;
  readonly client: DaemonClient | null | undefined;
};

const OPTIONS = AUTONOMY_MODES.map((mode) => ({
  value: mode,
  label: autonomyModeLabel(mode),
  hint: autonomyModeDescription(mode),
}));

/**
 * Top-bar Manual / Semi / Auto control for the open project.
 */
export function AutonomySwitch(props: AutonomySwitchProps) {
  const storeOf = bindProjectAutonomy({
    client: () => props.client ?? null,
    projectId: () => props.project?.id ?? null,
  });
  const visible = () => props.project != null && props.client != null;
  const mode = (): AutonomyMode => storeOf()?.snapshot()?.policy.mode ?? "semi";
  const acting = () => storeOf()?.acting() === true;
  const link = watchLink(() => props.client);
  const error = () => (link.up() ? (storeOf()?.error() ?? null) : null);

  return (
    <If when={visible()}>
      <View
        testID="top-bar-autonomy"
        class="flex-row items-center gap-2 flex-none"
      >
        <Text class="text-[12px] text-muted-foreground">Autonomy</Text>
        <SegmentedControl
          options={OPTIONS}
          value={mode()}
          disabled={acting() || storeOf()?.snapshot() == null}
          busy={acting()}
          testID="top-bar-autonomy-seg"
          accessibilityLabel="Autonomy mode"
          onChange={(next) => {
            const client = props.client;
            const store = storeOf();
            if (client == null || store == null) {
              return;
            }
            void store.setMode(client, next);
          }}
        />
        <If when={error() != null && error() !== ""}>
          <Text
            testID="top-bar-autonomy-error"
            class="text-[12px] text-destructive max-w-[160px] truncate"
          >
            {error()}
          </Text>
        </If>
      </View>
    </If>
  );
}
