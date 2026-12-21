import type { ModelStatsDto, ProjectId, StatsWindowDto } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type ModelStatsQuery = {
  readonly project?: ProjectId;
  readonly window: StatsWindowDto;
};

/**
 * Model stats for one window (`get_model_stats`).
 * Omitting `project` asks for every project on this machine.
 */
export async function getModelStats(
  client: DaemonClient,
  query: ModelStatsQuery,
): Promise<ModelStatsDto> {
  const outcome = await client.request({
    type: "get_model_stats",
    ...(query.project != null ? { project: query.project } : {}),
    window: query.window,
  });
  return expectOutput(outcome, "model_stats", "get_model_stats").stats;
}
