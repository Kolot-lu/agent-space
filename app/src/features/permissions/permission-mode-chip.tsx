import type { PermissionMode } from "../../generated";
import { ChipMenu, ComposerChip } from "../../ui";
import { PERMISSION_MODE_OPTIONS, permissionModeHint, permissionModeLabel } from "./permission-mode";

export type PermissionModeChipProps = {
  readonly value: PermissionMode;
  readonly onChange: (mode: PermissionMode) => void;
  readonly disabled?: boolean;
  readonly busy?: boolean;
  readonly error?: string | null;
  readonly testID: string;
};

/**
 * Permission mode as a composer-toolbar pill that opens a list upward.
 * Same options and copy as the segmented selector.
 */
export function PermissionModeChip(props: PermissionModeChipProps) {
  return (
    <ChipMenu
      testID={props.testID}
      options={PERMISSION_MODE_OPTIONS}
      value={props.value}
      onPick={(mode) => props.onChange(mode as PermissionMode)}
      disabled={props.disabled}
      error={props.error}
      trigger={(open) => (
        <ComposerChip
          interactive
          testID={props.testID}
          icon="shield"
          label={permissionModeLabel(props.value)}
          accessibilityLabel={`Permission mode: ${permissionModeLabel(props.value)}`}
          tooltip={permissionModeHint(props.value)}
          expanded={open}
          disabled={props.disabled}
          busy={props.busy}
        />
      )}
    />
  );
}
