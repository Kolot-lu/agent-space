import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_CATALOG_PROVIDERS } from "../src/features/settings/sample-models";
import { ProviderSelect } from "../src/ui";

/**
 * Full-catalog provider select for screenshot review (scroll to end via listOffsetY).
 */
function Harness() {
  const value = signal("claude");
  const open = signal(true);
  return (
    <View testID="provider-select-shot-root" class="flex-1 bg-background p-8">
      <View class="w-[320px]">
        <ProviderSelect
          label="Provider"
          value={value()}
          providers={SAMPLE_CATALOG_PROVIDERS}
          open={open()}
          onOpenChange={(next) => open.set(next)}
          onChange={(next) => value.set(next)}
          listOffsetY={10_000}
          testID="shot-provider"
        />
      </View>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
