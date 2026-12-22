import { Text, View } from "nsh";
import { Chip } from "../../../ui";
import type { ProjectDevice } from "../project-types";

/** "Run on device" picker of the New project sheet; offline devices can't be chosen. */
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
              label={device().online ? device().name : `${device().name} (offline)`}
              icon="cpu"
              selected={props.selected === device().id}
              onPress={
                props.disabled === true || !device().online
                  ? undefined
                  : () => props.onSelect(device().id)
              }
            />
          )}
        </Each>
      </View>
    </View>
  );
}
