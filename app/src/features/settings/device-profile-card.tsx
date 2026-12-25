import { Text, View } from "nsh";
import type { ResourceView } from "../../generated";
import {
  Button,
  Icon,
  Panel,
  RadioCard,
  RadioCardGroup,
  StatusPill,
  Switch,
} from "../../ui";
import {
  DEVICE_PROFILE_OPTIONS,
  backgroundStatusCopy,
  budgetTiles,
  hardwareLine,
} from "./resources-copy";
import type { ResourcesProfileController } from "./resources-profile";

export type DeviceProfileCardProps = {
  readonly view: ResourceView;
  readonly controller: ResourcesProfileController;
};

/**
 * Settings › Resources “This device”: profile, hardware, budget, background gate.
 */
export function DeviceProfileCard(props: DeviceProfileCardProps) {
  const chosen = () => props.view.budget.source === "user";
  const status = () => backgroundStatusCopy(props.view.background);
  return (
    <Panel testID="resources-device" class="px-4 py-3.5 gap-3">
      <View class="flex-row items-center gap-2.5 flex-wrap">
        <Icon name="cpu" size={16} color="fg-2" decorative />
        <Text
          testID="resources-device-title"
          class="text-[13px] font-semibold text-foreground"
        >
          This device
        </Text>
        <View class="flex-1" />
        <If when={!chosen()}>
          <Text
            testID="resources-profile-detected"
            class="text-[12px] text-fg-3"
          >
            Detected automatically
          </Text>
        </If>
        <If when={chosen()}>
          <View class="flex-row items-center gap-1">
            <Text class="text-[12px] text-fg-3">Chosen by you ·</Text>
            <Button
              label="Use detected"
              variant="link"
              size="sm"
              testID="resources-use-detected"
              class="h-5 px-0.5"
              disabled={props.controller.busy()}
              onPress={() => {
                void props.controller.useDetected();
              }}
            />
          </View>
        </If>
      </View>
      <RadioCardGroup
        accessibilityLabel="Device profile"
        testID="resources-profile-group"
      >
        <Each of={[...DEVICE_PROFILE_OPTIONS]} key={(option) => option.value}>
          {(option) => (
            <RadioCard
              testID={`resources-profile-${option().value}`}
              label={option().label}
              description={option().description}
              checked={props.view.budget.profile === option().value}
              disabled={props.controller.busy()}
              onSelect={() => {
                void props.controller.chooseProfile(option().value);
              }}
            />
          )}
        </Each>
      </RadioCardGroup>
      <View class="flex-row items-center gap-1.5">
        <Icon name="cpu" size={12} color="fg-3" decorative />
        <Text testID="resources-hardware" class="text-[12px] text-muted-foreground">
          {hardwareLine(props.view.facts)}
        </Text>
      </View>
      <View class="border-t border-border pt-2.5 gap-2">
        <View class="flex-row items-center gap-2 flex-wrap">
          <Text class="flex-1 text-[13px] font-medium text-foreground">
            What this profile gives
          </Text>
          <StatusPill
            testID="resources-background"
            kind={status().kind}
            label={status().label}
          />
        </View>
        <View class="flex-row gap-2">
          <Each of={[...budgetTiles(props.view.budget)]} key={(tile) => tile.id}>
            {(tile) => (
              <View class="flex-1 min-w-0 rounded-(--radius-panel) border border-border bg-surface-2 px-2.5 py-2">
                <Text class="text-[12px] text-muted-foreground">{tile().label}</Text>
                <Text
                  testID={`resources-budget-${tile().id}`}
                  class="mt-0.5 text-[18px] font-semibold tabular-nums text-foreground"
                >
                  {tile().value}
                </Text>
              </View>
            )}
          </Each>
        </View>
        <Text class="text-[12px] text-fg-3">
          Read-only. Background work (indexing, embeddings, cleanup) follows this
          profile.
        </Text>
        <View
          testID="resources-fast-indexing"
          class="flex-row items-center gap-3 border-t border-border pt-2.5"
        >
          <View class="flex-1 min-w-0 gap-0.5">
            <Text class="text-[13px] font-medium text-foreground">
              Index faster when idle and plugged in
            </Text>
            <Text class="text-[12px] text-fg-3">
              Uses more of the CPU while nothing else is running and no agent is
              working. Slows down within seconds when you start working or unplug.
            </Text>
          </View>
          <Switch
            checked={props.view.fast_indexing}
            disabled={props.controller.busy()}
            testID="resources-fast-indexing-switch"
            accessibilityLabel="Index faster when idle and plugged in"
            onChange={(checked) => {
              void props.controller.chooseFastIndexing(checked);
            }}
          />
        </View>
      </View>
      <If when={props.controller.actionError() != null}>
        <Text
          testID="resources-profile-error"
          class="text-[12px] text-destructive"
        >
          {props.controller.actionError() ?? ""}
        </Text>
      </If>
    </Panel>
  );
}
