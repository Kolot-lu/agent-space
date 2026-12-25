import { View, computed, signal, type ListRef, type ScrollEvent } from "nsh";
import { Icon } from "./icons";

/** Distance from the end (points) beyond which the timeline counts as scrolled up. */
const AWAY_THRESHOLD = 96;

export type JumpToLatest = {
  /** Pass to the timeline `List` as `ref`. */
  readonly bindList: (list: ListRef) => void;
  /** Pass to the timeline `List` as `onScroll`. */
  readonly onScroll: (event: ScrollEvent) => void;
  /** The user is scrolled up away from the newest item. */
  readonly away: () => boolean;
  /** New items arrived while the user was scrolled up. */
  readonly hasNew: () => boolean;
  /** Scroll smoothly to the newest item. */
  readonly jump: () => void;
};

/**
 * Tracks whether a timeline `List` is scrolled away from its end.
 * `itemCount` is the live number of items, used for the "new items" dot.
 * State changes only in the scroll and press handlers, never in effects.
 */
export function createJumpToLatest(itemCount: () => number): JumpToLatest {
  const awaySignal = signal(false);
  const baseline = signal(0);
  let list: ListRef | null = null;
  return {
    bindList: (next) => {
      list = next;
    },
    onScroll: (event) => {
      const distance =
        event.contentSize.height - (event.offset.y + event.size.height);
      const away = distance > AWAY_THRESHOLD;
      if (away && !awaySignal()) {
        baseline.set(itemCount());
      }
      if (away !== awaySignal()) {
        awaySignal.set(away);
      }
    },
    away: () => awaySignal(),
    hasNew: computed(() => awaySignal() && itemCount() > baseline()),
    jump: () => {
      list?.scrollToEnd({ animated: true });
      awaySignal.set(false);
    },
  };
}

export type JumpToLatestButtonProps = {
  readonly state: JumpToLatest;
  readonly testID?: string;
};

/**
 * Round down-arrow button floating at the bottom centre of a timeline.
 * Render it inside the (relative) container that wraps the `List`.
 */
export function JumpToLatestButton(props: JumpToLatestButtonProps) {
  return (
    <If when={props.state.away()}>
      <View
        class="absolute bottom-3 left-0 right-0 items-center"
        style={{ pointerEvents: "box-none" }}
      >
        <View
          testID={props.testID ?? "jump-to-latest"}
          role="button"
          accessibilityLabel="Jump to latest"
          onPress={props.state.jump}
          hitSlop={8}
          class="size-8 items-center justify-center rounded-full border border-border bg-card shadow-md hover:bg-surface-2 active:bg-surface-3"
        >
          <Icon name="arrow-down" size={14} color="foreground" decorative />
          <If when={props.state.hasNew()}>
            <View
              testID="jump-to-latest-new"
              class="absolute top-0 right-0 size-2.5 rounded-full border border-card bg-primary"
            />
          </If>
        </View>
      </View>
    </If>
  );
}
