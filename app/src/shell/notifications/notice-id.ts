/** What a pressed notification opens. */
export type NoticeTarget = {
  readonly device: string;
  readonly project: string;
  readonly agent: string | null;
};

const PREFIX = "kas-notice";

/** Notification id: it carries the target because a press can start the app anew. */
export function noticeId(notice: string, target: NoticeTarget): string {
  return [PREFIX, target.device, target.project, target.agent ?? "-", notice].join("|");
}

export function parseNoticeId(id: string): NoticeTarget | null {
  const [prefix, device, project, agent] = id.split("|");
  if (prefix !== PREFIX || device == null || project == null || agent == null) {
    return null;
  }
  return { device, project, agent: agent === "-" ? null : agent };
}
