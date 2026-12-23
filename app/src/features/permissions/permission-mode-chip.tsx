import { Text, View, signal } from "nsh";
import { Button as NshButton, Popover } from "nsh/base";
import type { PermissionMode } from "../../generated";
import { ComposerChip } from "../../ui";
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
  const open = signal(false);
  const failed = () => props.error != null && props.error !== "";
  function pick(mode: PermissionMode): void {
    open.set(false);
    props.onChange(mode);
  }
  return (
    <View class="flex-row items-center gap-1.5 min-w-0">
      <Popover
        open={open()}
        onOpenChange={(event) => {
          if (props.disabled !== true) {
            open.set(event.open);
          }
        }}
        placement="top"
        align="start"
        offset={4}
        margin={8}
        popupClass="min-w-[240px] rounded-(--radius) border border-border bg-popover p-1 shadow-sm transition-opacity duration-150 ease-out"
        popupStartingClass="opacity-0"
        popupEndingClass="opacity-0"
        trigger={
          <ComposerChip
            interactive
            testID={props.testID}
            icon="shield"
            label={permissionModeLabel(props.value)}
            accessibilityLabel={`Permission mode: ${permissionModeLabel(props.value)}`}
            tooltip={permissionModeHint(props.value)}
            expanded={open()}
            disabled={props.disabled}
            busy={props.busy}
          />
        }
      >
        <If when={open()}>
          <View testID={`${props.testID}-list`} class="gap-0.5">
            <Each of={[...PERMISSION_MODE_OPTIONS]} key={(option) => option.value}>
              {(option) => (
                <NshButton
                  testID={`${props.testID}-option-${option().value}`}
                  accessibilityLabel={option().label}
                  selected={option().value === props.value}
                  onPress={() => pick(option().value)}
                  class="rounded-(--radius-sm) px-2 py-1.5 gap-0.5 hover:bg-accent-soft selected:bg-accent-soft"
                >
                  <Text class="text-[13px] leading-[18px] text-popover-foreground">
                    {option().label}
                  </Text>
                  <Text class="text-[11px] leading-[14px] text-fg-3">{option().hint}</Text>
                </NshButton>
              )}
            </Each>
          </View>
        </If>
      </Popover>
      <If when={failed()}>
        <Text
          testID={`${props.testID}-error`}
          class="min-w-0 truncate text-[11px] leading-[14px] text-destructive"
        >
          {props.error}
        </Text>
      </If>
    </View>
  );
}
