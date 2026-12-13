import { Text, View } from "nsh";
import type {
  ModelChoice,
  ModelOption,
  PermissionMode,
  ProviderInfo,
} from "../../generated";
import { DEFAULT_PERMISSION_MODE, PermissionModeSelect } from "../permissions";
import { ModelPicker } from "../settings";
import { Button, TextInput } from "../../ui";

export type NewAgentFieldsProps = {
  readonly name: string;
  readonly role: string;
  readonly nameError?: string;
  readonly roleError?: string;
  readonly model: ModelChoice | null;
  readonly providers: readonly ProviderInfo[];
  readonly models: readonly ModelOption[] | null;
  readonly permissionMode: PermissionMode;
  readonly disabled?: boolean;
  readonly onNameChange: (value: string) => void;
  readonly onRoleChange: (value: string) => void;
  readonly onRoleBlur: () => void;
  readonly onModelChange: (value: ModelChoice) => void;
  readonly onProviderChange: (provider: string) => void;
  readonly isReady?: (provider: string) => boolean;
  readonly onSetup?: (provider: string) => void;
  readonly onPermissionModeChange: (mode: PermissionMode) => void;
};

/**
 * Name, role, model and permission mode for the new-agent sheet.
 */
export function NewAgentFields(props: NewAgentFieldsProps) {
  return (
    <View class="gap-3">
      <View class="gap-1.5">
        <Text class="text-[12px] font-medium text-muted-foreground">Name</Text>
        <TextInput
          testID="new-agent-name"
          value={props.name}
          onChange={props.onNameChange}
          placeholder="qa"
          accessibilityLabel="Agent name"
          disabled={props.disabled}
        />
        <If when={props.nameError != null && props.nameError !== ""}>
          <Text testID="new-agent-name-error" class="text-[13px] text-destructive">
            {props.nameError}
          </Text>
        </If>
      </View>
      <View class="gap-1.5">
        <Text class="text-[12px] font-medium text-muted-foreground">Role</Text>
        <TextInput
          testID="new-agent-role"
          value={props.role}
          onChange={props.onRoleChange}
          onBlur={props.onRoleBlur}
          placeholder="backend"
          accessibilityLabel="Role"
          autoCapitalize="none"
          disabled={props.disabled}
        />
        <If when={props.roleError != null && props.roleError !== ""}>
          <Text testID="new-agent-role-error" class="text-[13px] text-destructive">
            {props.roleError}
          </Text>
        </If>
      </View>
      <If when={props.model != null}>
        <ModelPicker
          testID="new-agent-model"
          value={props.model ?? { provider: "", model: "" }}
          onChange={props.onModelChange}
          providers={props.providers}
          models={props.models}
          onProviderChange={props.onProviderChange}
          isReady={props.isReady}
          onSetup={props.onSetup}
          disabled={props.disabled}
        />
      </If>
      <PermissionModeSelect
        testID="new-agent-permission"
        value={props.permissionMode}
        onChange={props.onPermissionModeChange}
        disabled={props.disabled}
      />
    </View>
  );
}

export type NewAgentFooterProps = {
  readonly submitting: boolean;
  readonly error: string | null;
  readonly onCancel: () => void;
  readonly onCreate: () => void;
};

/** Daemon error plus cancel / create. */
export function NewAgentFooter(props: NewAgentFooterProps) {
  return (
    <View class="gap-3">
      <If when={props.error != null && props.error !== ""}>
        <Text testID="new-agent-error" class="text-[13px] text-destructive">
          {props.error}
        </Text>
      </If>
      <View class="flex-row justify-end gap-2 pt-1">
        <Button
          label="Cancel"
          testID="new-agent-cancel"
          onPress={props.onCancel}
          disabled={props.submitting}
        />
        <Button
          label={props.submitting ? "Creating…" : "Create"}
          variant="primary"
          testID="new-agent-create"
          onPress={props.onCreate}
          disabled={props.submitting}
          busy={props.submitting}
        />
      </View>
    </View>
  );
}

export { DEFAULT_PERMISSION_MODE };
