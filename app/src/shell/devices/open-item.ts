import type { AppSession } from "../app-session";
import type { NeedsYouItem } from "./needs-you";

/** Opens the item's project on the device it lives on, then its agent. */
export function openNeedsYouItem(session: AppSession, item: NeedsYouItem): void {
  const project = session.projects()?.find((p) => p.id === item.project);
  if (project == null) {
    return;
  }
  session.projectDeviceNote(project, item.device);
  session.openProject(project);
  queueMicrotask(() => session.openAgent(item.agent));
}
