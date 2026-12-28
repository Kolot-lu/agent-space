import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { Chip } from "../src/ui/chip";
import { Button } from "../src/ui";

function Harness() {
  const chosen = signal("here");
  return (
    <View class="flex-1 bg-background p-4 gap-2 items-start">
      <Chip
        testID="chip-here"
        label="This computer"
        selected={chosen() === "here"}
        onPress={() => chosen.set("here")}
      />
      <Chip testID="chip-there" label="vps" selected={chosen() === "there"} />
      <Button label="Other" testID="chip-choose-other" onPress={() => chosen.set("there")} />
      <Chip testID="chip-note" label={chosen()} tone={chosen() === "there" ? "fail" : "default"} />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
