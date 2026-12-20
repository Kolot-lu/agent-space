import { Text, View } from "nsh";
import { Select } from "nsh/base";
import { formatClockHm, Icon, IconButton, Slider } from "../../ui";
import {
  REPLAY_SPEEDS,
  type ReplaySpeed,
} from "./timeline-helpers";

export type TimelineReplayProps = {
  readonly playing: boolean;
  readonly playhead: number;
  readonly from: number;
  readonly to: number;
  readonly speed: ReplaySpeed;
  readonly onTogglePlay: () => void;
  readonly onScrub: (at: number) => void;
  readonly onSpeed: (speed: ReplaySpeed) => void;
  readonly onSliderFocus: (focused: boolean) => void;
};

const SPEED_ITEMS = REPLAY_SPEEDS.map((speed) => ({
  value: String(speed),
  title: `${speed}×`,
}));

/**
 * Play, scrub slider, clock label and speed.
 */
export function TimelineReplay(props: TimelineReplayProps) {
  const span = Math.max(1, props.to - props.from);
  const sliderValue = () =>
    Math.round(((props.playhead - props.from) / span) * 1000);
  return (
    <View
      testID="timeline-replay"
      class="flex-row items-center gap-2"
    >
      <IconButton
        testID="timeline-play"
        icon={props.playing ? "pause" : "chev-right"}
        variant="default"
        size="default"
        accessibilityLabel={props.playing ? "Pause replay" : "Play replay"}
        onPress={props.onTogglePlay}
      />
      <Slider
        testID="timeline-scrub"
        class="flex-1"
        value={sliderValue()}
        min={0}
        max={1000}
        step={1}
        accessibilityLabel="Replay position"
        onFocusIn={() => props.onSliderFocus(true)}
        onFocusOut={() => props.onSliderFocus(false)}
        onChange={(value) => {
          const at = props.from + (value / 1000) * span;
          props.onScrub(at);
        }}
      />
      <Text
        testID="timeline-scrub-time"
        class="w-10 font-mono text-[12px] leading-[16px] text-foreground tabular-nums"
      >
        {formatClockHm(props.playhead)}
      </Text>
      <Select
        testID="timeline-speed"
        items={SPEED_ITEMS}
        value={String(props.speed)}
        accessibilityLabel="Replay speed"
        cover={false}
        offset={4}
        class="w-16 flex-none"
        popupClass="rounded-(--radius) border border-border bg-popover p-1 shadow-sm"
        itemClass="rounded-(--radius-sm) px-2 py-1.5 text-[13px] text-popover-foreground focus:bg-accent-soft"
        onChange={({ value }) => {
          const next = Number(value);
          if (next === 1 || next === 4 || next === 16) {
            props.onSpeed(next);
          }
        }}
        trigger={
          <View class="h-(--control-h-sm) w-16 flex-row items-center px-2 rounded-(--radius-sm) border border-input bg-card hover:bg-surface-2">
            <Text class="flex-1 min-w-0 text-[12px] text-foreground">
              {`${props.speed}×`}
            </Text>
            <Icon name="chev-down" size={12} color="fg-3" decorative />
          </View>
        }
      />
    </View>
  );
}
