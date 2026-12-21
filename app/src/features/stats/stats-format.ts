const MS_PER_MINUTE = 60_000;

/**
 * Active time for a stats cell: `31m`, `1h 20m`, `—` when missing.
 */
export function formatActiveDuration(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms)) {
    return "—";
  }
  const totalMinutes = Math.max(0, Math.round(ms / MS_PER_MINUTE));
  if (totalMinutes < 60) {
    return `${totalMinutes}m`;
  }
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  return `${hours}h ${String(minutes).padStart(2, "0")}m`;
}
