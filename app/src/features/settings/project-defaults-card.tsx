import { Text, View } from "nsh";
import type { ModelChoice, ModelDefaults, ModelOption, ProviderInfo } from "../../generated";
import { Button, Panel } from "../../ui";
import { choicesEqual } from "./model-catalog";
import { ModelPicker } from "./model-picker";

export type ProjectDefaultsCardProps = {
  readonly stored: ModelDefaults | null;
  readonly overriding: boolean;
  readonly coordinator: ModelChoice | null;
  readonly worker: ModelChoice | null;
  readonly coordinatorProviders: readonly ProviderInfo[];
  readonly workerProviders: readonly ProviderInfo[];
  readonly coordinatorModels: readonly ModelOption[] | null;
  readonly workerModels: readonly ModelOption[] | null;
  readonly error?: string | null;
  readonly saving?: boolean;
  readonly onOverride: () => void;
  readonly onCoordinatorChange: (value: ModelChoice) => void;
  readonly onWorkerChange: (value: ModelChoice) => void;
  readonly onProviderChange: (provider: string) => void;
  readonly isReady?: (provider: string) => boolean;
  readonly onSetup?: (provider: string) => void;
  readonly onSave: () => void;
  readonly onReset: () => void;
};

/**
 * Project defaults: global fallback, or two pickers with save and reset.
 */
export function ProjectDefaultsCard(props: ProjectDefaultsCardProps) {
  const showPickers = () => props.stored != null || props.overriding;
  const error = () => props.error ?? null;
  const dirty = () => {
    const coordinator = props.coordinator;
    const worker = props.worker;
    if (coordinator == null || worker == null) {
      return false;
    }
    if (props.stored == null) {
      return props.overriding;
    }
    return (
      !choicesEqual(coordinator, props.stored.coordinator) ||
      !choicesEqual(worker, props.stored.worker)
    );
  };
  return (
    <Panel testID="project-defaults" class="p-4 gap-3">
      <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
        Project defaults
      </Text>
      <If when={!showPickers()}>
        <View class="flex-row items-center gap-3">
          <Text
            testID="project-defaults-using-global"
            class="flex-1 text-[13px] leading-[18px] text-muted-foreground"
          >
            Using global defaults
          </Text>
          <Button
            label="Override"
            size="sm"
            testID="project-defaults-override"
            onPress={props.onOverride}
          />
        </View>
      </If>
      <If when={showPickers() && props.coordinator != null && props.worker != null}>
        <Text class="text-[12px] leading-[16px] text-fg-3">Coordinator</Text>
        <ModelPicker
          value={props.coordinator!}
          providers={props.coordinatorProviders}
          models={props.coordinatorModels}
          onChange={props.onCoordinatorChange}
          onProviderChange={props.onProviderChange}
          isReady={props.isReady}
          onSetup={props.onSetup}
          disabled={props.saving === true}
          testID="project-coordinator"
        />
        <Text class="text-[12px] leading-[16px] text-fg-3">Workers</Text>
        <ModelPicker
          value={props.worker!}
          providers={props.workerProviders}
          models={props.workerModels}
          onChange={props.onWorkerChange}
          onProviderChange={props.onProviderChange}
          isReady={props.isReady}
          onSetup={props.onSetup}
          disabled={props.saving === true}
          testID="project-worker"
        />
        <If when={error() != null && error() !== ""}>
          <Text
            testID="project-defaults-error"
            class="text-[12px] leading-[16px] text-destructive"
          >
            {error()}
          </Text>
        </If>
        <View class="flex-row gap-2">
          <Button
            label="Save"
            size="sm"
            variant="primary"
            testID="project-defaults-save"
            busy={props.saving === true}
            disabled={!dirty() || props.saving === true}
            onPress={props.onSave}
          />
          <Button
            label="Reset to global"
            size="sm"
            variant="ghost"
            testID="project-defaults-reset"
            disabled={props.saving === true}
            onPress={props.onReset}
          />
        </View>
      </If>
    </Panel>
  );
}
