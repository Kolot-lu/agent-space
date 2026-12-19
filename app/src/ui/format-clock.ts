/**
 * Local clock `HH:MM` for captions, ended-at labels and coordinator markers.
 */
export function formatClockHm(atMs: number): string {
  const date = new Date(atMs);
  const hours = String(date.getHours()).padStart(2, "0");
  const minutes = String(date.getMinutes()).padStart(2, "0");
  return `${hours}:${minutes}`;
}
