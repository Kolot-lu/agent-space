import { Text, View, mount } from "nsh";
import { Window } from "nsh/desktop";

/** Headless smoke entry: no daemon spawn (see App.tsx for real bootstrap). */
function Chrome() {
  return (
    <View class="flex-1 p-6 gap-2 bg-background">
      <Text class="text-xl font-semibold text-foreground" testID="app-title">
        Kolot Agent Space
      </Text>
      <Text testID="conn-status" class="text-muted-foreground">
        status: idle
      </Text>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Chrome />
  </Window>
));
