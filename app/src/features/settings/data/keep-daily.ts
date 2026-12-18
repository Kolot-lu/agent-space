export const KEEP_DAILY_MIN = 1;
export const KEEP_DAILY_MAX = 60;

/**
 * Parses and bounds the “Keep daily backups” field. Returns null when invalid.
 */
export function parseKeepDaily(raw: string): number | null {
  const trimmed = raw.trim();
  if (trimmed === "" || !/^\d+$/.test(trimmed)) {
    return null;
  }
  const value = Number.parseInt(trimmed, 10);
  if (
    !Number.isFinite(value) ||
    value < KEEP_DAILY_MIN ||
    value > KEEP_DAILY_MAX
  ) {
    return null;
  }
  return value;
}

/**
 * Inline validation message for the keep-daily field, or null when valid.
 */
export function keepDailyError(raw: string): string | null {
  if (parseKeepDaily(raw) != null) {
    return null;
  }
  return `Enter a number from ${KEEP_DAILY_MIN} to ${KEEP_DAILY_MAX}.`;
}
