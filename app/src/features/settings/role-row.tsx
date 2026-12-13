import { Text, View } from "nsh";
import type { ModelChoice, ModelOption, ProviderInfo, RoleModel } from "../../generated";
import { Button, ProviderModelChip, displayNameOf } from "../../ui";
import { ModelPicker } from "./model-picker";

export type RoleRowProps = {
  readonly role: RoleModel;
  readonly editing: boolean;
  readonly draft: ModelChoice | null;
  readonly providers: readonly ProviderInfo[];
  readonly models: readonly ModelOption[] | null;
  readonly error: string | null;
  readonly busy: boolean;
  readonly onEdit: () => void;
  readonly onChange: (value: ModelChoice) => void;
  readonly onProviderChange: (provider: string) => void;
  readonly isReady?: (provider: string) => boolean;
  readonly onSetup?: (provider: string) => void;
  readonly onSave: () => void;
  readonly onRemove: () => void;
};

/**
 * One role override: summary, or an inline picker with save and remove.
 */
export function RoleRow(props: RoleRowProps) {
  return (
    <View
      testID={`role-row-${props.role.role}`}
      class="gap-2 px-3 py-2 border-b border-border"
    >
      <View class="flex-row items-center gap-2">
        <Text class="w-[120px] text-[13px] font-medium text-foreground">
          {props.role.role}
        </Text>
        <If when={!props.editing}>
          <View testID={`role-summary-${props.role.role}`} class="flex-1 min-w-0">
            <ProviderModelChip
              provider={props.role.model.provider}
              displayName={displayNameOf(props.role.model.provider, props.providers)}
              model={props.role.model.model}
            />
          </View>
          <Button
            label="Edit"
            size="sm"
            variant="ghost"
            testID={`role-edit-${props.role.role}`}
            disabled={props.busy}
            onPress={props.onEdit}
          />
        </If>
      </View>
      <If when={props.editing && props.draft != null}>
        <ModelPicker
          value={props.draft!}
          providers={props.providers}
          models={props.models}
          onChange={props.onChange}
          onProviderChange={props.onProviderChange}
          isReady={props.isReady}
          onSetup={props.onSetup}
          disabled={props.busy}
          testID={`role-edit-model-${props.role.role}`}
        />
        <If when={props.error != null && props.error !== ""}>
          <Text
            testID={`role-error-${props.role.role}`}
            class="text-[12px] leading-[16px] text-destructive"
          >
            {props.error}
          </Text>
        </If>
        <View class="flex-row gap-2">
          <Button
            label="Save"
            size="sm"
            variant="primary"
            testID={`role-save-${props.role.role}`}
            busy={props.busy}
            onPress={props.onSave}
          />
          <Button
            label="Remove"
            size="sm"
            variant="dangerOutline"
            testID={`role-remove-${props.role.role}`}
            disabled={props.busy}
            onPress={props.onRemove}
          />
        </View>
      </If>
    </View>
  );
}
