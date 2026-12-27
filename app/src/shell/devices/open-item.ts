import type { AgentId, Project } from "../../generated";
import type { NeedsYouItem } from "./needs-you";

/** Where an item lives: its device, project and, when known, agent. */
export type ItemTarget = {
  readonly device: string;
  readonly project: string;
  readonly agent: string | null;
  /** Set when the item is a question: it is answered in "Needs you", not at the agent. */
  readonly questionId?: string | null;
};

/** What opening an item needs from the app session. */
export type ItemOpener = {
  readonly projects: () => readonly Project[] | null;
  readonly projectDeviceNote: (project: Project, device: string) => void;
  readonly openProject: (project: Project) => void;
  readonly openAgent: (agent: AgentId) => void;
  readonly openQuestion: (question: string) => void;
};

/** Opens the item's project on the device it lives on, then its question or agent. */
export function openDeviceItem(session: ItemOpener, item: ItemTarget): void {
  const project = session.projects()?.find((p) => p.id === item.project);
  if (project == null) {
    return;
  }
  session.projectDeviceNote(project, item.device);
  session.openProject(project);
  const { agent, questionId } = item;
  if (questionId != null) {
    queueMicrotask(() => session.openQuestion(questionId));
  } else if (agent != null) {
    queueMicrotask(() => session.openAgent(agent));
  }
}

export function openNeedsYouItem(session: ItemOpener, item: NeedsYouItem): void {
  openDeviceItem(session, { ...item, questionId: item.question?.id });
}
