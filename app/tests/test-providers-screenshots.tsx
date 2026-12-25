import { mount } from "nsh";
import { Scroll, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { ProviderCard, SAMPLE_SETUP_STATUSES } from "../src/features/providers";

const STATES = [
  "not_installed",
  "installing",
  "found",
  "needs_sign_in",
  "signing_in",
  "ready",
  "problem",
] as const;

/**
 * One card per setup state for visual review screenshots.
 */
function ScreenshotBoard() {
  return (
    <View testID="providers-screenshot-root" class="flex-1 bg-background">
      <Scroll class="flex-1" contentClass="p-6 gap-4">
        <Text testID="providers-screenshot-title" class="text-[16px] font-semibold text-foreground">
          Provider card states
        </Text>
        <View class="flex-row flex-wrap gap-3">
          <Each of={[...STATES]}>
            {(state) => (
              <View class="w-[320px]">
                <Text class="text-[11px] uppercase tracking-wider text-fg-3 mb-1">{state()}</Text>
                <ProviderCard
                  status={SAMPLE_SETUP_STATUSES[state()]!}
                  models={state() === "ready" ? ["opus", "sonnet", "haiku"] : undefined}
                  testID={`shot-card-${state()}`}
                  onInstall={() => undefined}
                  onCancelInstall={() => undefined}
                  onUseBinary={() => undefined}
                  onSignIn={() => undefined}
                  onApiKey={() => undefined}
                  onReopen={() => undefined}
                  onCancelSignIn={() => undefined}
                  onManage={() => undefined}
                  onFix={() => undefined}
                />
              </View>
            )}
          </Each>
          <View class="w-[320px]">
            <Text class="text-[11px] uppercase tracking-wider text-fg-3 mb-1">
              needs_sign_in, checking
            </Text>
            <ProviderCard
              status={{ ...SAMPLE_SETUP_STATUSES.needs_sign_in!, checking: true }}
              testID="shot-card-checking"
              onSignIn={() => undefined}
              onApiKey={() => undefined}
            />
          </View>
        </View>
      </Scroll>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <ScreenshotBoard />
  </Window>
));
