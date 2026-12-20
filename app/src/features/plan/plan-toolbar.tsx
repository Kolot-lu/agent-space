import { Text, View } from "nsh";
import type { PhaseView } from "../../generated";
import { Icon, IconButton, SegmentedControl, SelectField } from "../../ui";
import { planPhaseLabel } from "./plan-phase-list";

export type PlanTab = "map" | "phases";

export type PlanToolbarProps = {
  readonly tab: PlanTab;
  readonly onTab: (tab: PlanTab) => void;
  readonly phases: readonly PhaseView[];
  readonly phaseId: string | null;
  readonly onPhase: (id: string | null) => void;
  readonly zoom: number;
  readonly onZoomOut: () => void;
  readonly onZoomIn: () => void;
  readonly onFit: () => void;
  readonly onRoot: () => void;
  readonly showMapControls: boolean;
};

/**
 * Plan header: title, Mind map / Phases, phase filter and zoom.
 */
export function PlanToolbar(props: PlanToolbarProps) {
  const phaseOptions = () => [
    { value: "all", label: "All phases" },
    ...props.phases.map((view) => ({
      value: view.phase.id,
      label: planPhaseLabel(view),
    })),
  ];
  return (
    <View class="flex-row items-center gap-2.5 px-5 py-3 border-b border-border flex-wrap">
      <Text
        testID="plan-title"
        class="text-[20px] leading-[26px] font-semibold text-foreground"
      >
        Plan
      </Text>
      <SegmentedControl
        testID="plan-tabs"
        accessibilityLabel="Plan view"
        value={props.tab}
        options={[
          { value: "map", label: "Mind map" },
          { value: "phases", label: "Phases" },
        ]}
        onChange={(value) => props.onTab(value)}
      />
      <View class="flex-1" />
      <If when={props.tab === "map" && props.showMapControls}>
        <View class="w-[170px]">
          <SelectField
            label="Phase"
            testID="plan-phase"
            value={props.phaseId ?? "all"}
            options={phaseOptions()}
            onChange={(value) => props.onPhase(value === "all" ? null : value)}
          />
        </View>
      </If>
      <If when={props.tab === "map" && props.showMapControls}>
        <View
          class="flex-row items-center gap-0.5"
          accessibilityLabel="Zoom"
        >
          <IconButton
            icon="minus"
            size="sm"
            variant="ghost"
            accessibilityLabel="Zoom out"
            testID="plan-zoom-out"
            onPress={props.onZoomOut}
          />
          <Text
            testID="plan-zoom"
            class="w-[44px] text-center text-[12px] text-muted-foreground tabular-nums"
          >
            {`${Math.round(props.zoom * 100)}%`}
          </Text>
          <IconButton
            icon="plus"
            size="sm"
            variant="ghost"
            accessibilityLabel="Zoom in"
            testID="plan-zoom-in"
            onPress={props.onZoomIn}
          />
          <IconButton
            icon="fit"
            size="sm"
            variant="ghost"
            accessibilityLabel="Fit to window"
            testID="plan-fit"
            onPress={props.onFit}
          />
          <IconButton
            icon="plan"
            size="sm"
            variant="ghost"
            accessibilityLabel="Root"
            testID="plan-root"
            onPress={props.onRoot}
          />
        </View>
      </If>
    </View>
  );
}

export function PlanLegend() {
  return (
    <View class="flex-row items-center gap-3.5 px-5 py-2 flex-wrap">
      <Text class="text-[12px] text-fg-3">Legend</Text>
      <LegendItem icon="check-circle" color="s-done" label="Done" />
      <LegendItem icon="activity" color="s-run" label="In progress" />
      <LegendItem icon="hourglass" color="s-wait" label="Needs you" />
      <LegendItem icon="circle" color="s-idle" label="Todo" />
      <View class="flex-row items-center gap-1.5">
        <View class="w-[22px] h-[1.5px] border-t border-dashed border-fg-3" />
        <Text class="text-[12px] text-muted-foreground">depends on</Text>
      </View>
    </View>
  );
}

function LegendItem(props: {
  readonly icon: "check-circle" | "activity" | "hourglass" | "circle";
  readonly color: "s-done" | "s-run" | "s-wait" | "s-idle";
  readonly label: string;
}) {
  return (
    <View class="flex-row items-center gap-1">
      <Icon name={props.icon} size={12} color={props.color} decorative />
      <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
    </View>
  );
}
