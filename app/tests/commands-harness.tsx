import { mount } from "nsh";
import { Window } from "nsh/desktop";
import type { CommandRun, SystemLoadSnapshot } from "../src/generated";
import {
  CommandsScreen,
  SAMPLE_COMMANDS_BUSY,
  SAMPLE_COMMANDS_EMPTY,
  SAMPLE_COMMANDS_KILLED,
  SAMPLE_COMMANDS_MEMORY,
  SAMPLE_COMMANDS_NORMAL,
  SAMPLE_COMMAND_AGENTS,
  SAMPLE_COMMAND_DOCS,
  SAMPLE_COMMAND_PROJECT,
  SAMPLE_OUTPUT_KILLED,
  createCommandsStore,
  sampleSnapshot,
} from "../src/features/commands";

export type CommandsHarnessView =
  | "normal"
  | "empty"
  | "busy"
  | "memory"
  | "killed"
  | "output";

type ViewSeed = {
  readonly runs: readonly CommandRun[];
  readonly snapshot: SystemLoadSnapshot;
  readonly openOutput?: boolean;
  readonly withNames?: boolean;
};

const SEEDS: Record<CommandsHarnessView, ViewSeed> = {
  normal: {
    runs: SAMPLE_COMMANDS_NORMAL,
    snapshot: sampleSnapshot({ ram: 64, cpu: 58, heavy: 2, queued: 2 }),
    withNames: true,
  },
  empty: {
    runs: SAMPLE_COMMANDS_EMPTY,
    snapshot: sampleSnapshot({
      ram: 31,
      cpu: 6,
      heavy: 2,
      queued: 0,
      runningHeavy: 0,
    }),
  },
  busy: {
    runs: SAMPLE_COMMANDS_BUSY,
    snapshot: sampleSnapshot({ ram: 88, cpu: 91, heavy: 2, queued: 6 }),
    withNames: true,
  },
  memory: {
    runs: SAMPLE_COMMANDS_MEMORY,
    snapshot: sampleSnapshot({ ram: 88, cpu: 74, heavy: 2, queued: 2 }),
    withNames: true,
  },
  killed: {
    runs: SAMPLE_COMMANDS_KILLED,
    snapshot: sampleSnapshot({ ram: 78, cpu: 66, heavy: 2, queued: 2 }),
    withNames: true,
  },
  output: {
    runs: SAMPLE_COMMANDS_KILLED,
    snapshot: sampleSnapshot({ ram: 78, cpu: 66, heavy: 2, queued: 2 }),
    withNames: true,
    openOutput: true,
  },
};

/**
 * Seeds the Commands screen for a screenshot / harness view and mounts it.
 */
export function mountCommandsView(view: CommandsHarnessView): void {
  const seed = SEEDS[view];
  function Harness() {
    const store = createCommandsStore();
    store.seed({ runs: [...seed.runs], snapshot: seed.snapshot });
    if (seed.openOutput === true) {
      store.seedOutput("cmd-fk", SAMPLE_OUTPUT_KILLED);
    }
    return (
      <CommandsScreen
        client={null}
        store={store}
        projects={
          seed.withNames === true
            ? [SAMPLE_COMMAND_PROJECT, SAMPLE_COMMAND_DOCS]
            : undefined
        }
        agents={seed.withNames === true ? SAMPLE_COMMAND_AGENTS : undefined}
        deviceName="This Mac"
        deviceMeta="macOS · 64 GB"
      />
    );
  }
  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
