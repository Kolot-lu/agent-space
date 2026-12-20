import type {
  FeedEntryDto,
  FeedEntryId,
  ProjectId,
  ReportDto,
  TaskId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Newest project-feed entries (`list_feed`). Default limit 50, max 500.
 */
export async function listFeed(
  client: DaemonClient,
  project: ProjectId,
  before?: FeedEntryId,
  limit?: number,
): Promise<FeedEntryDto[]> {
  const outcome = await client.request({
    type: "list_feed",
    project,
    ...(before != null ? { before } : {}),
    ...(limit != null ? { limit } : {}),
  });
  return expectOutput(outcome, "feed", "list_feed").entries;
}

/**
 * Reports for a project (newest first) or one task (oldest first) (`list_reports`).
 */
export async function listReports(
  client: DaemonClient,
  project: ProjectId,
  task?: TaskId,
  limit?: number,
): Promise<ReportDto[]> {
  const outcome = await client.request({
    type: "list_reports",
    project,
    ...(task != null ? { task } : {}),
    ...(limit != null ? { limit } : {}),
  });
  return expectOutput(outcome, "reports", "list_reports").reports;
}
