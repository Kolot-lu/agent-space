import { Text, View } from "nsh";
import { Switch } from "nsh/base";
import { Panel } from "../../../ui";
import { FieldError } from "../field-error";

export type CoordinatorEditSwitchProps = {
  readonly enabled: boolean;
  readonly error: string | null;
  readonly onChange: (enabled: boolean) => void;
};

/**
 * "Let the coordinator edit…" switch row.
 * No bottom border: the design's next row (Location) is not shipped yet.
 */
export function CoordinatorEditSwitch(props: CoordinatorEditSwitchProps) {
  return (
    <Panel testID="project-general-coordinator" class="px-4">
      <View class="flex-row items-center gap-4 py-3">
        <View class="flex-1 gap-0.5 min-w-0">
          <Text class="text-[13px] leading-[18px] font-medium text-foreground">
            Let the coordinator edit name, icon and description
          </Text>
          <Text class="text-[12px] leading-[16px] text-fg-3">
            Every change shows here with Undo, and in Change history.
          </Text>
          <FieldError
            testID="project-general-coordinator-error"
            message={props.error}
          />
        </View>
        <Switch
          testID="project-general-coordinator-switch"
          checked={props.enabled}
          accessibilityLabel="Let the coordinator edit name, icon and description"
          onChange={({ checked }) => props.onChange(checked)}
          class="flex-none"
          trackClass="w-[38px] rounded-full bg-muted p-0.5 checked:bg-accent transition-colors"
          thumbClass="size-4 rounded-full bg-background transition-transform checked:translate-x-[18px]"
        />
      </View>
    </Panel>
  );
}
