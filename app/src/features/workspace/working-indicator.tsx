import { Text, View } from "nsh";
import { OrbitMark } from "../../ui";

/** Small animated mark with "Working…" shown above the composer while a turn runs. */
export function WorkingIndicator() {
  return (
    <View
      testID="chat-working"
      class="flex-row items-center gap-2 pb-2 flex-none"
      accessibilityLabel="Working"
      accessibilityLiveRegion="polite"
    >
      <OrbitMark size={18} periodMs={2400} />
      <Text class="text-[12px] leading-[16px] text-fg-3">Working…</Text>
    </View>
  );
}
