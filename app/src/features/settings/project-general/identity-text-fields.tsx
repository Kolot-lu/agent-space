import { Text, View } from "nsh";
import { TextInput } from "../../../ui";
import { FieldError } from "../field-error";
import { CoordinatorChangedMarker } from "./coordinator-changed-marker";

export type IdentityTextFieldsProps = {
  readonly name: string;
  readonly root: string;
  readonly description: string;
  readonly nameError: string | null;
  readonly descError: string | null;
  readonly nameMarkedAt: number | null;
  readonly descMarkedAt: number | null;
  readonly restored: boolean;
  readonly descMax: number;
  readonly onNameChange: (value: string) => void;
  readonly onNameCommit: () => void;
  readonly onDescChange: (value: string) => void;
  readonly onDescCommit: () => void;
  readonly onUndoCoordinator: () => void;
};

/**
 * Name and short description fields with coordinator markers and counter.
 */
export function IdentityTextFields(props: IdentityTextFieldsProps) {
  return (
    <>
      <View class="gap-1 max-w-[420px]">
        <Text class="text-[12px] leading-[16px] font-medium text-muted-foreground">
          Name
        </Text>
        <TextInput
          testID="project-general-name"
          accessibilityLabel="Name"
          value={props.name}
          onChange={props.onNameChange}
          onBlur={props.onNameCommit}
          returnKeyType="done"
        />
        <Text class="text-[12px] leading-[16px] text-fg-3">
          {`Display name only. The folder stays ${props.root}.`}
        </Text>
        <FieldError testID="project-general-name-error" message={props.nameError} />
        <If when={props.nameMarkedAt != null}>
          <CoordinatorChangedMarker
            testID="project-general-name-coordinator"
            atMs={props.nameMarkedAt!}
            onUndo={props.onUndoCoordinator}
          />
        </If>
      </View>
      <View class="gap-1 max-w-[620px]">
        <Text class="text-[12px] leading-[16px] font-medium text-muted-foreground">
          Short description
        </Text>
        <TextInput
          testID="project-general-description"
          accessibilityLabel="Short description"
          value={props.description}
          multiline
          class="min-h-[56px]"
          onChange={props.onDescChange}
          onBlur={props.onDescCommit}
        />
        <View class="flex-row items-center gap-2 flex-wrap">
          <If when={props.descMarkedAt != null}>
            <View class="flex-1">
              <CoordinatorChangedMarker
                testID="project-general-description-coordinator"
                atMs={props.descMarkedAt!}
                onUndo={props.onUndoCoordinator}
              />
            </View>
          </If>
          <If when={props.restored}>
            <Text
              testID="project-general-restored"
              class="flex-1 text-[12px] leading-[16px] text-muted-foreground"
            >
              Restored your text.
            </Text>
          </If>
          <Text
            testID="project-general-description-count"
            class="text-[12px] leading-[16px] text-fg-3 tabular-nums ml-auto"
          >
            {`${props.description.length} / ${props.descMax}`}
          </Text>
        </View>
        <FieldError
          testID="project-general-description-error"
          message={props.descError}
        />
      </View>
    </>
  );
}
