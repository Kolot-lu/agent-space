import type { UpdateNotice } from "./store";

/** The line under a card after Update. */
export function updateNoticeText(name: string, notice: UpdateNotice | undefined): string {
  if (notice == null) {
    return "";
  }
  const version = notice.version == null ? "" : ` ${notice.version}`;
  return notice.kind === "latest"
    ? `${name}${version} is the latest version`
    : `${name} updated to${version}`;
}
