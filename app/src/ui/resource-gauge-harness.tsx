import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { Button } from "./button";
import { ResourceGauge } from "./resource-gauge";

const percent = signal(40);

mount(() => (
  <Window id="main" title="Gauge">
    <View class="p-4 gap-3 bg-background">
      <ResourceGauge label="RAM" icon="ram" percent={percent()} warnAt={85} testID="gauge" />
      <Button label="Raise" testID="gauge-raise" onPress={() => percent.set(90)} />
    </View>
  </Window>
));
