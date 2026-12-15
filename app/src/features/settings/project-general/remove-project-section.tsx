import { Text, View } from "nsh";
import { Button, Panel } from "../../../ui";
import type { RemoveProjectController } from "./remove-project-controller";
import { RemoveProjectSheet } from "./remove-project-sheet";

export type RemoveProjectSectionProps = {
  readonly name: string;
  readonly root: string;
  readonly controller: RemoveProjectController;
};

/**
 * Project settings → General: last section that opens the remove confirmation.
 */
export function RemoveProjectSection(props: RemoveProjectSectionProps) {
  return (
    <>
      <Panel testID="remove-project-section" class="p-4 gap-3">
        <View class="gap-1">
          <Text
            testID="remove-project-section-title"
            class="text-[13px] leading-[18px] font-medium text-foreground"
          >
            Remove project
          </Text>
          <Text class="text-[12px] leading-[16px] text-fg-3">
            Removes this project and its agents, tasks and history from Kolot
            Agent Space. Files in the project folder are not touched.
          </Text>
        </View>
        <Button
          label="Remove project…"
          variant="dangerOutline"
          testID="remove-project-open"
          class="self-start"
          onPress={props.controller.openSheet}
        />
      </Panel>
      <RemoveProjectSheet
        name={props.name}
        root={props.root}
        controller={props.controller}
      />
    </>
  );
}
