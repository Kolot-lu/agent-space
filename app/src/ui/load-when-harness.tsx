import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { Button } from "./button";
import { loadWhen } from "./load-when";

function Harness() {
  const key = signal<string | null>("a");
  const loading = signal(false);
  const loads = signal<string[]>([]);
  loadWhen(
    () => key(),
    async (value) => {
      loading.set(true); // written straight away, outside any effect
      await Promise.resolve();
      loads.update((list) => [...list, value]);
      loading.set(false);
    },
  );
  return (
    <View class="p-4 gap-2 bg-background">
      <Text testID="loads">{`loads:${loads().join(",")}`}</Text>
      <Text testID="loading">{`loading:${loading()}`}</Text>
      <Button label="B" testID="set-b" onPress={() => key.set("b")} />
      <Button label="None" testID="set-none" onPress={() => key.set(null)} />
      <Button label="A" testID="set-a" onPress={() => key.set("a")} />
    </View>
  );
}

mount(() => (
  <Window id="main" title="Load when">
    <Harness />
  </Window>
));
