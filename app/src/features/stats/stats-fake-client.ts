import type { DaemonClient } from "../../api";
import type {
  Command,
  Event,
  ModelStatsDto,
  StatsWindowDto,
} from "../../generated";
import { createToolingFake, type FakeReply } from "../tooling/tooling-fake";
import {
  STATS_AFTER_HINT,
  STATS_ALL_PROJECTS,
  STATS_EMPTY,
  STATS_MODEL_SETTINGS,
  STATS_PROJECTS,
  STATS_PROVIDERS,
  STATS_WITH_HINT,
} from "./stats-fixtures";

export type StatsFakeOptions = {
  readonly empty?: boolean;
  readonly applyError?: string;
};

export type StatsFake = {
  readonly client: DaemonClient;
  readonly ready: () => boolean;
  readonly commandLog: () => string;
  readonly emit: (event: Event) => void;
};

/** In-memory model-stats daemon for tests and screenshots. */
export function createStatsFakeClient(options?: StatsFakeOptions): StatsFake {
  let applied = false;
  return createToolingFake("stats-harness", (command) =>
    answer(command, options, applied, () => {
      applied = true;
    }),
  );
}

function answer(
  command: Command,
  options: StatsFakeOptions | undefined,
  applied: boolean,
  markApplied: () => void,
): FakeReply {
  if (command.type === "get_model_stats") {
    return {
      type: "model_stats",
      stats: statsFor(command, options, applied),
    };
  }
  if (command.type === "list_providers") {
    return { type: "providers", providers: [...STATS_PROVIDERS] };
  }
  if (command.type === "list_projects") {
    return { type: "projects", projects: [...STATS_PROJECTS] };
  }
  if (command.type === "set_role_model") {
    return applyHint(command, options, markApplied);
  }
  return { fail: `unexpected ${command.type}` };
}

function statsFor(
  command: { project?: string; window: StatsWindowDto },
  options: StatsFakeOptions | undefined,
  applied: boolean,
): ModelStatsDto {
  if (options?.empty === true) {
    return STATS_EMPTY;
  }
  if (applied && command.project != null) {
    return STATS_AFTER_HINT;
  }
  if (command.project == null) {
    return windowRows(STATS_ALL_PROJECTS, command.window);
  }
  return windowRows(STATS_WITH_HINT, command.window);
}

function windowRows(stats: ModelStatsDto, window: StatsWindowDto): ModelStatsDto {
  if (window === "last7_days") {
    return {
      ...stats,
      rows: stats.rows.map((row) => ({ ...row, tasks: Math.max(1, row.tasks - 1) })),
    };
  }
  return stats;
}

function applyHint(
  _command: Extract<Command, { type: "set_role_model" }>,
  options: StatsFakeOptions | undefined,
  markApplied: () => void,
): FakeReply {
  if (options?.applyError != null) {
    return { fail: options.applyError };
  }
  markApplied();
  return { type: "model_settings", settings: STATS_MODEL_SETTINGS };
}
