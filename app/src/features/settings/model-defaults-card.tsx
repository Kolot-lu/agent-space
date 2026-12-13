import { Text, View } from "nsh";
import type { ModelChoice, ModelOption, ProviderInfo } from "../../generated";
import { Button, Panel } from "../../ui";
import { choicesEqual } from "./model-catalog";
import { ModelPicker } from "./model-picker";

export type ModelDefaultsCardProps = {
  readonly title: string;
  readonly subtitle: string;
  readonly testID: string;
  readonly value: ModelChoice;
  readonly saved: ModelChoice;
  readonly providers: readonly ProviderInfo[];
  readonly models: readonly ModelOption[] | null;
  readonly modelsError?: string | null;
  readonly error?: string | null;
  readonly saving?: boolean;
  readonly disabled?: boolean;
  readonly onChange: (value: ModelChoice) => void;
  readonly onProviderChange: (provider: string) => void;
  readonly isReady?: (provider: string) => boolean;
  readonly onSetup?: (provider: string) => void;
  readonly onSave: () => void;
};

/**
 * One defaults card: picker plus a Save button enabled only after a change.
 */
export function ModelDefaultsCard(props: ModelDefaultsCardProps) {
  const dirty = () => !choicesEqual(props.value, props.saved);
  const modelsError = () => props.modelsError ?? null;
  const error = () => props.error ?? null;
  return (
    <Panel class="p-4 gap-3">
      <View class="flex-row items-baseline gap-2">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          {props.title}
        </Text>
        <Text class="text-[12px] leading-[16px] text-fg-3 flex-1">{props.subtitle}</Text>
      </View>
      <ModelPicker
        value={props.value}
        providers={props.providers}
        models={props.models}
        onChange={props.onChange}
        onProviderChange={props.onProviderChange}
        isReady={props.isReady}
        onSetup={props.onSetup}
        disabled={props.disabled === true || props.saving === true}
        testID={props.testID}
      />
      <If when={modelsError() != null && modelsError() !== ""}>
        <Text
          testID={`${props.testID}-models-error`}
          class="text-[12px] leading-[16px] text-destructive"
        >
          {modelsError()}
        </Text>
      </If>
      <If when={error() != null && error() !== ""}>
        <Text
          testID={`${props.testID}-error`}
          class="text-[12px] leading-[16px] text-destructive"
        >
          {error()}
        </Text>
      </If>
      <Button
        label="Save"
        variant="primary"
        size="sm"
        testID={`${props.testID}-save`}
        busy={props.saving === true}
        disabled={!dirty() || props.saving === true || props.disabled === true}
        onPress={props.onSave}
      />
    </Panel>
  );
}
