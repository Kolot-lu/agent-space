import { Text, View } from "nsh";
import { Menu, MenuItem } from "nsh/base";
import type { AutonomyPolicy, AutonomyState } from "../../../generated";
import { Button, Chip, IconButton } from "../../../ui";
import {
  AutonomyStoppedBanner,
  autonomyModeHint,
  autonomyModeLabel,
} from "../../autonomy";

export { AutonomyStoppedBanner };

export type AutonomyHeaderProps = {
  readonly policy: AutonomyPolicy | null;
  readonly state: AutonomyState | null;
  readonly acting?: boolean;
  readonly onPause: () => void;
};

/**
 * Feed header chip: mode + one-line hint, Pause while running.
 */
export function AutonomyHeader(props: AutonomyHeaderProps) {
  const running = () => props.state?.kind === "running";
  return (
    <View
      testID="feed-autonomy-header"
      class="flex-row items-center gap-2 min-w-0"
    >
      <If when={props.policy != null}>
        <Chip
          testID="feed-autonomy-chip"
          label={autonomyModeLabel(props.policy!.mode)}
          selected
        />
        <Text class="text-[12px] leading-[16px] text-muted-foreground truncate">
          {autonomyModeHint(props.policy!.mode)}
        </Text>
      </If>
      <If when={running()}>
        <Menu
          align="end"
          offset={4}
          popupClass="min-w-[140px] p-1 rounded-(--radius-panel) bg-popover border border-border shadow-lg"
          trigger={
            <IconButton
              icon="chev-down"
              size="sm"
              testID="feed-autonomy-menu"
              accessibilityLabel="Autonomy actions"
            />
          }
        >
          <MenuItem
            testID="feed-autonomy-pause"
            disabled={props.acting === true}
            onSelect={() => props.onPause()}
            class="flex-row items-center gap-2 px-2 py-1.5 rounded-(--radius) hover:bg-surface-2"
          >
            <Text class="text-[13px] text-foreground">Pause</Text>
          </MenuItem>
        </Menu>
      </If>
    </View>
  );
}

export type FeedLoadErrorProps = {
  readonly message: string | null;
  readonly onRetry: () => void;
};

/**
 * Inline load error with Retry.
 */
export function FeedLoadError(props: FeedLoadErrorProps) {
  return (
    <If when={props.message != null && props.message !== ""}>
      <View
        testID="feed-load-error"
        class="px-5 py-2 flex-row items-center gap-2 flex-none"
      >
        <Text class="flex-1 text-[13px] leading-[18px] text-destructive">
          {props.message}
        </Text>
        <Button
          label="Retry"
          size="sm"
          testID="feed-load-retry"
          onPress={() => props.onRetry()}
        />
      </View>
    </If>
  );
}
