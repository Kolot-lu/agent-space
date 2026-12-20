import { Text, View } from "nsh";
import { Panel } from "../../ui";
import type { DetectorRow } from "./onboarding-summary";

export type OnboardingDetectorsProps = {
  readonly rows: readonly DetectorRow[];
};

/**
 * Detector step list: name, result and a short file hint.
 */
export function OnboardingDetectors(props: OnboardingDetectorsProps) {
  return (
    <Panel
      testID="onboarding-detectors"
      class="overflow-hidden"
    >
      <Each of={[...props.rows]} key={(row) => row.id}>
        {(row) => (
          <View
            testID={`onboarding-detector-${row().id}`}
            class="flex-row items-center gap-2.5 px-3.5 py-2.5 border-b border-border"
          >
            <Text class="w-[160px] flex-none text-[13px] font-medium text-foreground">
              {row().name}
            </Text>
            <View class="flex-1 min-w-0 gap-0.5">
              <Text
                testID={`onboarding-detector-${row().id}-result`}
                class="text-[13px] text-foreground"
              >
                {row().result}
              </Text>
              <If when={row().detail !== ""}>
                <Text class="text-[12px] font-mono text-fg-3 truncate">
                  {row().detail}
                </Text>
              </If>
            </View>
          </View>
        )}
      </Each>
    </Panel>
  );
}
