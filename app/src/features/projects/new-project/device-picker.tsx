import { Text, View } from "nsh";
import { Chip } from "../../../ui";
import type { ProjectDevice } from "../project-types";

function labelOf(device: ProjectDevice): string {
  if (device.viewOnly === true) {
    return `${device.name} (view only)`;
  }
  return device.online ? device.name : `${device.name} (offline)`;
}

/** "Run on device" picker of the New project sheet; offline and view-only devices can't be chosen. */
export function DevicePicker(props: {
  readonly devices: readonly ProjectDevice[];
  readonly selected?: string;
  readonly disabled?: boolean;
  readonly onSelect: (id: string) => void;
}) {
  return (
    <View testID="projects-create-device" class="gap-1.5">
      <Text class="text-[12px] font-semibold text-muted-foreground">Run on device</Text>
      <View class="flex-row flex-wrap gap-1.5">
        <Each of={props.devices} key={(d: ProjectDevice) => d.id}>
          {(device) => (
            <Chip
              testID={`projects-create-device-${device().id}`}
              label={labelOf(device())}
              icon="cpu"
              selected={props.selected === device().id}
              onPress={
                props.disabled === true || !device().online || device().viewOnly === true
                  ? undefined
                  : () => props.onSelect(device().id)
              }
            />
          )}
        </Each>
      </View>
      <Each
        of={props.devices.filter((d) => d.viewOnly === true)}
        key={(d: ProjectDevice) => d.id}
      >
        {(device) => (
          <Text
            testID={`projects-create-viewonly-${device().id}`}
            class="text-[12px] leading-[16px] text-fg-3"
          >
            {`You can only look at projects on ${device().name}. Pair it again with full access to create one.`}
          </Text>
        )}
      </Each>
    </View>
  );
}
