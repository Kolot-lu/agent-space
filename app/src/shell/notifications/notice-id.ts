/** What a pressed notification opens. */
export type NoticeTarget = {
  readonly device: string;
  readonly project: string;
  readonly agent: string | null;
  readonly questionId?: string | null;
};

const PREFIX = "kas-notice";

/** Notification id: it carries the target because a press can start the app anew. */
export function noticeId(notice: string, target: NoticeTarget): string {
  return [PREFIX, target.device, target.project, target.agent ?? "-", notice, target.questionId ?? "-"].join("|");
}

export function parseNoticeId(id: string): NoticeTarget | null {
  const [prefix, device, project, agent, , question] = id.split("|");
  if (prefix !== PREFIX || device == null || project == null || agent == null) {
    return null;
  }
  const target = { device, project, agent: agent === "-" ? null : agent };
  return question == null || question === "-" ? target : { ...target, questionId: question };
}
