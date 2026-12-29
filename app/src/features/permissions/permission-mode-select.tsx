import { Text, View } from "nsh";
import type { PermissionMode } from "../../generated";
import { SegmentedControl } from "../../ui";
import { permissionModeOptions } from "./permission-mode";
import { PermissionModeChip, type PermissionModeChipProps } from "./permission-mode-chip";

export type PermissionModeSelectProps = Omit<PermissionModeChipProps, "testID"> & {
  readonly testID?: string;
  /** `chip` is the compact composer-toolbar pill; default is the segmented control. */
  readonly variant?: "segmented" | "chip";
};

/**
 * Segmented selector for agent permission modes.
 */
export function PermissionModeSelect(props: PermissionModeSelectProps) {
  const testID = props.testID ?? "permission-mode";
  if (props.variant === "chip") {
    return (
      <PermissionModeChip
        testID={testID}
        value={props.value}
        onChange={props.onChange}
        disabled={props.disabled}
        busy={props.busy}
        error={props.error}
        provider={props.provider}
      />
    );
  }
  return (
    <View class="gap-1 self-start" testID={testID}>
      <SegmentedControl
        options={permissionModeOptions(props.provider)}
        value={props.value}
        onChange={props.onChange}
        disabled={props.disabled}
        busy={props.busy}
        accessibilityLabel="Permission mode"
        testID={`${testID}-control`}
      />
      <If when={props.error != null && props.error !== ""}>
        <Text
          testID={`${testID}-error`}
          class="text-[12px] leading-[16px] text-destructive"
        >
          {props.error}
        </Text>
      </If>
    </View>
  );
}
