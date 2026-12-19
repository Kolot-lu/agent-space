/**
 * Local screenshot file name: `Screenshot HH-MM-SS.png`.
 */
export function screenshotAttachmentName(now: Date = new Date()): string {
  const hh = String(now.getHours()).padStart(2, "0");
  const mm = String(now.getMinutes()).padStart(2, "0");
  const ss = String(now.getSeconds()).padStart(2, "0");
  return `Screenshot ${hh}-${mm}-${ss}.png`;
}

/**
 * Clock for lightbox captions: `HH:MM`.
 */
export function formatAttachmentClock(atMs: number): string {
  const date = new Date(atMs);
  const hh = String(date.getHours()).padStart(2, "0");
  const mm = String(date.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}
