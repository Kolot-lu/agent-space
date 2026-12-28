import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import {
  AgentCommandLine,
  CommandsScreen,
  createCommandsStore,
  sampleRun,
  sampleSnapshot,
} from "../src/features/commands";
import { agentCommandHintFor } from "../src/features/commands/agent-waiting";

/** A heavy command with a short one beside it, one finished beside and one alone. */
const RUNS = [
  sampleRun({
    id: "heavy",
    agent: "agent-tests",
    argv: ["cargo", "test"],
    class: "test",
    status: { type: "running" },
    queuedAgo: 90_000,
    startedAgo: 80_000,
  }),
  {
    ...sampleRun({
      id: "short",
      agent: "agent-backend",
      argv: ["nsh", "check"],
      class: "build",
      status: { type: "running" },
      queuedAgo: 20_000,
      startedAgo: 10_000,
    }),
    light_lane: true,
  },
  {
    ...sampleRun({
      id: "done-beside",
      agent: "agent-backend",
      argv: ["cargo", "fmt"],
      class: "build",
      status: { type: "exited", code: 0 },
      queuedAgo: 200_000,
      startedAgo: 190_000,
      finishedAgo: 180_000,
    }),
    light_lane: true,
  },
  sampleRun({
    id: "done-alone",
    agent: "agent-tests",
    argv: ["cargo", "build"],
    class: "build",
    status: { type: "exited", code: 0 },
    queuedAgo: 400_000,
    startedAgo: 390_000,
    finishedAgo: 300_000,
  }),
];

function Harness() {
  const store = createCommandsStore();
  store.seed({
    runs: [...RUNS],
    snapshot: {
      ...sampleSnapshot({ ram: 50, cpu: 30, heavy: 2, runningHeavy: 1 }),
      running_light: 1,
    },
  });
  return (
    <View testID="light-lane" class="flex-1 bg-background">
      <View class="px-4 pt-3 flex-none">
        <AgentCommandLine
          testID="light-lane-agent"
          hint={agentCommandHintFor(RUNS, "agent-backend")!}
        />
      </View>
      <CommandsScreen client={null} store={store} />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
