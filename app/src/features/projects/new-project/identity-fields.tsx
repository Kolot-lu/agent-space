import { Text, View } from "nsh";
import { Checkbox } from "nsh/base";
import { Panel, TextInput } from "../../../ui";
import { projectMonogramLetter } from "../../../ui/project-icon";
import { DESCRIPTION_MAX } from "./constants";

/**
 * Name, optional description, and coordinator setup checkbox.
 */
export function IdentityFields(props: {
  readonly name: string;
  readonly description: string;
  readonly coordinatorSetup: boolean;
  readonly disabled: boolean;
  readonly onNameChange: (value: string) => void;
  readonly onDescriptionChange: (value: string) => void;
  readonly onCoordinatorChange: (value: boolean) => void;
}) {
  const letter = projectMonogramLetter(props.name);
  return (
    <View class="gap-3">
      <View class="flex-row gap-3 items-start">
        <View
          testID="projects-create-monogram"
          class="size-12 flex-none items-center justify-center rounded-[10px] border border-border bg-muted"
          accessibilityLabel="Project icon preview"
        >
          <Text class="text-[21px] leading-[24px] font-semibold text-muted-foreground">
            {letter}
          </Text>
        </View>
        <View class="flex-1 gap-2 min-w-0">
          <View class="gap-1">
            <Text class="text-[12px] leading-[16px] font-medium text-muted-foreground">
              Name
            </Text>
            <TextInput
              testID="projects-create-name"
              value={props.name}
              onChange={props.onNameChange}
              placeholder="Project name"
              accessibilityLabel="Project name"
              disabled={props.disabled}
            />
            <Text class="text-[12px] leading-[16px] text-fg-3">
              From the folder name. Icon and description can be set later.
            </Text>
          </View>
          <View class="gap-1">
            <Text class="text-[12px] leading-[16px] font-medium text-muted-foreground">
              Description · optional
            </Text>
            <TextInput
              testID="projects-create-description"
              value={props.description}
              onChange={props.onDescriptionChange}
              placeholder="What is this project? One or two lines."
              accessibilityLabel="Description"
              multiline
              class="min-h-[56px]"
              disabled={props.disabled}
            />
            <Text
              testID="projects-create-description-count"
              class="text-[12px] leading-[16px] text-fg-3 tabular-nums self-end"
            >
              {`${props.description.length} / ${DESCRIPTION_MAX}`}
            </Text>
          </View>
        </View>
      </View>

      <Panel class="border-accent bg-accent-soft">
        <Checkbox
          testID="projects-create-coordinator"
          checked={props.coordinatorSetup}
          disabled={props.disabled}
          onChange={({ checked }) => props.onCoordinatorChange(checked)}
          accessibilityLabel="Let the coordinator set up this project"
          class="flex-row items-start gap-2.5 px-3 py-2.5"
          indicatorClass="mt-0.5 size-4 flex-none items-center justify-center rounded border border-border bg-card checked:border-accent checked:bg-accent"
          indicator={
            <Text class="text-[10px] leading-[12px] text-primary-foreground">
              {props.coordinatorSetup ? "✓" : ""}
            </Text>
          }
        >
          <View class="flex-1 gap-0.5 min-w-0">
            <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
              Let the coordinator set up this project
            </Text>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              It reads the folder, then fills in the description, icon, roles and a first
              plan in the project Feed. You approve each step.
            </Text>
          </View>
        </Checkbox>
      </Panel>
    </View>
  );
}
