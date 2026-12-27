import { listPendingPermissions, listProjects, listQuestions, type DaemonClient } from "../../api";
import { forUser, waitingSince } from "../../features/questions/user-questions";
import type { AgentId, PermissionRequest, ProjectId, QuestionDto } from "../../generated";

const QUESTION_LIMIT = 50;

/** One thing waiting for the user on some device. */
export type NeedsYouItem = {
  readonly key: string;
  readonly device: string;
  readonly deviceName: string;
  readonly project: ProjectId;
  readonly projectName: string;
  readonly kind: "permission" | "question";
  readonly agent: AgentId;
  /** What is asked, one line. */
  readonly text: string;
  readonly at: number;
  readonly permission?: PermissionRequest;
  readonly question?: QuestionDto;
};

export type DeviceRef = { readonly id: string; readonly name: string };

/** Pending permission requests and questions for the user of every project on one device. */
export async function loadDeviceNeedsYou(
  client: DaemonClient,
  device: DeviceRef,
): Promise<NeedsYouItem[]> {
  const projects = await listProjects(client);
  const perProject = await Promise.all(
    projects.map(async (project) => {
      const [permissions, questions] = await Promise.all([
        listPendingPermissions(client, project.id),
        listQuestions(client, project.id, true, QUESTION_LIMIT),
      ]);
      const base = { device: device.id, deviceName: device.name, project: project.id, projectName: project.name };
      const fromPermissions = permissions.map(
        (permission): NeedsYouItem => ({
          ...base,
          key: `${device.id}:perm:${permission.id}`,
          kind: "permission",
          agent: permission.agent_id,
          text: permission.tool_title,
          at: permission.created_at,
          permission,
        }),
      );
      // An `open` question waits for the coordinator, not for the user.
      const fromQuestions = forUser(questions).map(
        (question): NeedsYouItem => ({
          ...base,
          key: `${device.id}:q:${question.id}`,
          kind: "question",
          agent: question.asker,
          text: question.text,
          at: waitingSince(question),
          question,
        }),
      );
      return [...fromPermissions, ...fromQuestions];
    }),
  );
  return perProject.flat();
}

/** Permissions first (an agent is stopped on them), then the longest waiting. */
export function sortNeedsYou(items: readonly NeedsYouItem[]): NeedsYouItem[] {
  return [...items].sort(
    (a, b) =>
      (a.kind === b.kind ? 0 : a.kind === "permission" ? -1 : 1) ||
      a.at - b.at ||
      a.deviceName.localeCompare(b.deviceName) ||
      a.key.localeCompare(b.key),
  );
}
