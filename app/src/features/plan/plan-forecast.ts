import type { Forecast } from "../../generated";

export const NO_FORECAST = "No forecast yet";

/**
 * Working hours for a forecast: whole hours, or `< 1 h` when the value is
 * positive but rounds below one hour.
 */
export function formatWorkingHours(hours: number): string {
  if (!Number.isFinite(hours) || hours <= 0) {
    return "< 1 h";
  }
  if (hours < 1) {
    return "< 1 h";
  }
  return `${Math.round(hours)} h`;
}

/**
 * Forecast line used on the Phases tab and the product summary.
 * Missing forecast → "No forecast yet".
 */
export function formatForecast(forecast: Forecast | undefined): string {
  if (forecast == null) {
    return NO_FORECAST;
  }
  const p50 = formatWorkingHours(forecast.p50_hours);
  const p85 = formatWorkingHours(forecast.p85_hours);
  const left = p50.startsWith("<") ? `${p50} left` : `~${p50} left`;
  return `${left} (P50) · ${p85} cautious (P85) · ${forecast.confidence} confidence`;
}
