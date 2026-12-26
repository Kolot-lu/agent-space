import { effect } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent, ModelOption, ProviderInfo } from "../../generated";
import { ChipMenu, ComposerChip, ProviderLogo, displayNameOf } from "../../ui";
import {
  modelLabel,
  modelOptionLabels,
  modelPrimaryTitle,
} from "../settings/model-catalog";
import { createModelChange } from "./model-change";

export type ModelChipsProps = {
  readonly agent: Agent;
  readonly client?: DaemonClient;
  readonly providers: readonly ProviderInfo[];
  /** The provider's models; `null` until they are loaded. */
  readonly models: readonly ModelOption[] | null;
  readonly disabled?: boolean;
};

/**
 * Provider · model and reasoning-effort chips. With the provider's model list loaded they open
 * a menu that switches the live agent; the label follows the pick at once and reverts on error.
 */
export function ModelChips(props: ModelChipsProps) {
  const change = createModelChange();
  effect(() => {
    // Read before the guard so the effect also reruns when the pending choice or busy flag moves.
    change.settle(props.agent.model);
  });
  const shown = () => change.pending() ?? props.agent.model;
  const provider = () => displayNameOf(props.agent.model.provider, props.providers);
  const modelText = () => modelLabel(shown().model, props.models);
  const current = (): ModelOption | undefined =>
    props.models?.find((option) => option.id === shown().model);
  const efforts = (): readonly string[] => current()?.reasoning_efforts ?? [];
  const effort = () => shown().reasoning_effort ?? "";
  const canSwitch = () => props.client != null && props.models != null && props.models.length > 0;
  const locked = () => props.disabled === true || !canSwitch();

  function pickModel(id: string): void {
    const next = props.models?.find((option) => option.id === id);
    if (props.client == null || next == null) {
      return;
    }
    const kept = next.reasoning_efforts.includes(effort()) ? effort() : undefined;
    void change.apply(props.client, props.agent, id, kept);
  }
  function pickEffort(value: string): void {
    if (props.client != null) {
      void change.apply(props.client, props.agent, shown().model, value);
    }
  }

  const modelOptions = () => {
    const labels = modelOptionLabels(props.models ?? []);
    return (props.models ?? []).map((option) => ({
      value: option.id,
      label: labels.get(option.id)?.title ?? modelPrimaryTitle(option),
      hint: labels.get(option.id)?.detail,
    }));
  };

  return (
    <>
      <ChipMenu
        testID="composer-model"
        options={modelOptions()}
        value={shown().model}
        onPick={pickModel}
        disabled={locked()}
        error={change.error()}
        minWidth="min-w-[260px]"
        trigger={(open) => (
          <ComposerChip
            interactive={canSwitch()}
            testID="composer-model"
            leading={
              <ProviderLogo
                provider={props.agent.model.provider}
                size={16}
                displayName={provider()}
              />
            }
            label={provider()}
            detail={modelText()}
            accessibilityLabel={`Provider and model: ${provider()} ${modelText()}`}
            tooltip="Switch model"
            expanded={open}
            disabled={locked()}
            busy={change.busy()}
          />
        )}
      />
      <If when={effort() !== "" || efforts().length > 0}>
        <ChipMenu
          testID="composer-effort"
          options={efforts().map((value) => ({ value, label: value }))}
          value={effort()}
          onPick={pickEffort}
          disabled={locked() || efforts().length === 0}
          trigger={(open) => (
            <ComposerChip
              interactive={canSwitch() && efforts().length > 0}
              testID="composer-effort"
              icon="lightbulb"
              label={effort() === "" ? "default" : effort()}
              accessibilityLabel={`Reasoning effort: ${effort() === "" ? "default" : effort()}`}
              tooltip="Switch reasoning effort"
              expanded={open}
              disabled={locked()}
              busy={change.busy()}
            />
          )}
        />
      </If>
    </>
  );
}
