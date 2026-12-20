import { Text, View } from "nsh";
import type { AutonomyState } from "../../generated";
import { Banner, Button, formatClockHm } from "../../ui";
import { stopReasonText } from "./autonomy-copy";

export type AutonomyStoppedBannerProps = {
  readonly state: AutonomyState | null;
  readonly acting?: boolean;
  readonly onResume: () => void;
};

/**
 * Banner while autonomy is stopped: reason, time, Resume.
 */
export function AutonomyStoppedBanner(props: AutonomyStoppedBannerProps) {
  const stopped = () =>
    props.state != null && props.state.kind === "stopped" ? props.state : null;
  return (
    <If when={stopped()}>
      {(halt) => (
        <Banner
          testID="feed-autonomy-banner"
          tone="warn"
          actions={
            <Button
              label="Resume"
              size="sm"
              variant="primary"
              testID="feed-autonomy-resume"
              disabled={props.acting === true}
              onPress={() => props.onResume()}
            />
          }
        >
          <View class="gap-0.5">
            <Text class="text-[13px] leading-[18px] text-foreground">
              {`Autonomy stopped: ${stopReasonText(halt().reason)}`}
            </Text>
            <Text class="font-mono text-[12px] leading-[16px] text-muted-foreground">
              {formatClockHm(halt().at)}
            </Text>
          </View>
        </Banner>
      )}
    </If>
  );
}
