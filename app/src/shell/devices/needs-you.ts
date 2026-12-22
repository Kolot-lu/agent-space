import { listPendingPermissions, listProjects, listQuestions, type DaemonClient } from "../../api";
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

/** Pending permission requests and open questions of every project on one device. */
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
      const fromQuestions = questions.map(
        (question): NeedsYouItem => ({
          ...base,
          key: `${device.id}:q:${question.id}`,
          kind: "question",
          agent: question.asker,
          text: question.text,
          at: question.created_at,
          question,
        }),
      );
      return [...fromPermissions, ...fromQuestions];
    }),
  );
  return perProject.flat();
}

/** Longest waiting first; permissions before questions on ties, then device and key. */
export function sortNeedsYou(items: readonly NeedsYouItem[]): NeedsYouItem[] {
  return [...items].sort(
    (a, b) =>
      a.at - b.at ||
      (a.kind === b.kind ? 0 : a.kind === "permission" ? -1 : 1) ||
      a.deviceName.localeCompare(b.deviceName) ||
      a.key.localeCompare(b.key),
  );
}
