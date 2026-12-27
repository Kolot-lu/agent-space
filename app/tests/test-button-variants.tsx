import { Text, View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { Button, type ButtonVariant } from "../src/ui/button";

const VARIANTS: readonly ButtonVariant[] = [
  "default",
  "primary",
  "danger",
  "dangerOutline",
  "ghost",
  "link",
];

/** Every button variant, enabled and disabled, for the theme screenshots. */
function Harness() {
  return (
    <View testID="button-variants" class="flex-1 bg-background p-4 gap-3">
      {VARIANTS.map((variant) => (
        <View class="flex-row items-center gap-3">
          <Text class="w-[110px] text-[12px] text-muted-foreground">{variant}</Text>
          <Button label="Enabled" icon="trash" variant={variant} onPress={() => undefined} />
          <Button label="Disabled" icon="trash" variant={variant} disabled />
        </View>
      ))}
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
