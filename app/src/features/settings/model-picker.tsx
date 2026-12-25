import { Text, View, effect } from "nsh";
import type { ModelChoice, ModelOption, ProviderInfo } from "../../generated";
import { ProviderSelect, SegmentedControl, SelectField } from "../../ui";
import {
  choicesEqual,
  copyChoice,
  modelOptionLabels,
  normalizeChoice,
} from "./model-catalog";

/** Change / setup callbacks shared by every settings ModelPicker host. */
export type ModelSetupCallbacks = {
  readonly onChange: (value: ModelChoice) => void;
  readonly onProviderChange: (provider: string) => void;
  readonly isReady?: (provider: string) => boolean;
  readonly onSetup?: (provider: string) => void;
};

export type ModelPickerProps = {
  readonly value: ModelChoice;
  readonly providers: readonly ProviderInfo[];
  readonly models: readonly ModelOption[] | null;
  /** Parent loads `models` for this provider. The picker normalizes once they arrive. */
  readonly disabled?: boolean;
  readonly testID?: string;
} & ModelSetupCallbacks;

/**
 * Provider, model and reasoning effort in one row.
 * Effort is hidden when the selected model lists none.
 * A provider change asks the parent to load that catalog, then
 * {@link normalizeChoice} picks a model that catalog actually has.
 */
export function ModelPicker(props: ModelPickerProps) {
  effect(() => {
    const models = props.models;
    const value = props.value;
    if (models == null || models.length === 0) {
      return;
    }
    const normalized = normalizeChoice(value, models);
    if (!choicesEqual(normalized, value)) {
      // The host writes its state in `onChange`: not inside this run.
      queueMicrotask(() => props.onChange(normalized));
    }
  });

  function modelOptions() {
    const models = props.models ?? [];
    const labels = modelOptionLabels(models);
    return models.map((model) => {
      const label = labels.get(model.id) ?? { title: model.id };
      return {
        value: model.id,
        label: label.title,
        detail: label.detail,
      };
    });
  }

  function currentEfforts(): readonly string[] {
    const models = props.models ?? [];
    const match = models.find((model) => model.id === props.value.model);
    return match?.reasoning_efforts ?? [];
  }

  function selectedEffort(): string {
    const efforts = currentEfforts();
    const current = props.value.reasoning_effort;
    if (current != null && efforts.includes(current)) {
      return current;
    }
    return efforts[0] ?? "";
  }

  function changeProvider(provider: string): void {
    if (provider === props.value.provider) {
      return;
    }
    props.onChange(copyChoice({ ...props.value, provider }));
    props.onProviderChange(provider);
  }

  function changeModel(model: string): void {
    props.onChange(
      normalizeChoice(
        {
          provider: props.value.provider,
          model,
          reasoning_effort: props.value.reasoning_effort,
        },
        props.models ?? [],
      ),
    );
  }

  function changeEffort(effort: string): void {
    props.onChange({
      provider: props.value.provider,
      model: props.value.model,
      reasoning_effort: effort,
    });
  }

  const testID = () => props.testID ?? "model-picker";
  const modelsReady = () => props.models != null;
  return (
    <View testID={testID()} class="flex-row items-end gap-3">
      <ProviderSelect
        label="Provider"
        value={props.value.provider}
        providers={props.providers}
        onChange={changeProvider}
        isReady={props.isReady}
        onSetup={props.onSetup}
        disabled={props.disabled}
        testID={`${testID()}-provider`}
      />
      <SelectField
        label="Model"
        value={modelsReady() ? props.value.model : null}
        options={modelOptions()}
        onChange={changeModel}
        placeholder={modelsReady() ? "Choose" : "Loading models"}
        disabled={props.disabled === true || !modelsReady()}
        testID={`${testID()}-model`}
      />
      <If when={currentEfforts().length > 0}>
        <View class="flex-1 min-w-0 gap-1">
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            Reasoning effort
          </Text>
          <SegmentedControl
            options={currentEfforts().map((effort) => ({
              value: effort,
              label: effortLabel(effort),
            }))}
            value={selectedEffort()}
            onChange={changeEffort}
            disabled={props.disabled}
            accessibilityLabel="Reasoning effort"
            testID={`${testID()}-effort`}
          />
        </View>
      </If>
    </View>
  );
}

function effortLabel(effort: string): string {
  if (effort.length === 0) {
    return effort;
  }
  return effort.charAt(0).toUpperCase() + effort.slice(1);
}
