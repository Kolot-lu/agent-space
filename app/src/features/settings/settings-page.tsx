import type { JSX } from "nsh";
import { Scroll, Text, View, cleanup } from "nsh";

type Flag<T> = {
  set: (value: T) => void;
};

/**
 * Marks loading, clears `error`, runs `task`, then clears loading unless the owner is gone.
 * Call from an effect so the cleanup stays with that effect.
 */
export function finishWhenMounted(
  loading: Flag<boolean>,
  error: Flag<string | null>,
  task: (isAlive: () => boolean) => Promise<void>,
): void {
  let alive = true;
  loading.set(true);
  error.set(null);
  void task(() => alive).finally(() => {
    if (alive) {
      loading.set(false);
    }
  });
  cleanup(() => {
    alive = false;
  });
}

export type SettingsPageProps = {
  readonly testID: string;
  readonly title: string;
  readonly titleTestID: string;
  readonly subtitle: string;
  readonly children?: JSX.Element;
};

/**
 * Shared column for model settings: title, subtitle, then the page body.
 */
export function SettingsPage(props: SettingsPageProps) {
  return (
    <View testID={props.testID} class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-6">
        <View class="w-full max-w-[860px] gap-4">
          <View class="gap-1">
            <Text
              testID={props.titleTestID}
              class="text-[20px] leading-[26px] font-semibold text-foreground"
            >
              {props.title}
            </Text>
            <Text class="text-[13px] leading-[18px] text-muted-foreground">
              {props.subtitle}
            </Text>
          </View>
          {props.children}
        </View>
      </Scroll>
    </View>
  );
}
