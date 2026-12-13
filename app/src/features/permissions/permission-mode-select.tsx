import { Text, View } from "nsh";
import type { PermissionMode } from "../../generated";
import { SegmentedControl } from "../../ui";
import { PERMISSION_MODE_OPTIONS } from "./permission-mode";

export type PermissionModeSelectProps = {
  readonly value: PermissionMode;
  readonly onChange: (mode: PermissionMode) => void;
  readonly disabled?: boolean;
  readonly busy?: boolean;
  readonly error?: string | null;
  readonly testID?: string;
};

/**
 * Segmented selector for agent permission modes.
 */
export function PermissionModeSelect(props: PermissionModeSelectProps) {
  const testID = props.testID ?? "permission-mode";
  return (
    <View class="gap-1 self-start" testID={testID}>
      <SegmentedControl
        options={PERMISSION_MODE_OPTIONS}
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
