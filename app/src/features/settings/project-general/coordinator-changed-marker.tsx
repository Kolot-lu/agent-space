import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Icon } from "../../../ui";
import { formatCoordinatorTime } from "./identity-diff";

export type CoordinatorChangedMarkerProps = {
  readonly atMs: number;
  readonly onUndo: () => void;
  readonly testID: string;
};

/**
 * "Changed by coordinator · HH:MM · Undo" under a field the coordinator set.
 */
export function CoordinatorChangedMarker(props: CoordinatorChangedMarkerProps) {
  return (
    <View
      testID={props.testID}
      class="flex-row items-center gap-1.5 flex-wrap"
    >
      <Icon name="activity" size={12} color="accent" decorative />
      <Text class="text-[12px] leading-[16px] text-muted-foreground">
        {`Changed by coordinator · ${formatCoordinatorTime(props.atMs)} ·`}
      </Text>
      <NshButton
        testID={`${props.testID}-undo`}
        accessibilityLabel="Undo coordinator change"
        onPress={props.onUndo}
        class="h-5 px-1 rounded-(--radius-sm) hover:bg-accent-soft active:opacity-80"
      >
        <Text class="text-[12px] leading-[16px] text-accent">Undo</Text>
      </NshButton>
    </View>
  );
}
