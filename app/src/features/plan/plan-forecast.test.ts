import { expect, test } from "nsh/test";
import { formatForecast, formatWorkingHours } from "./plan-forecast";
import type { Forecast } from "../../generated";

function forecast(
  confidence: Forecast["confidence"],
  p50: number,
  p85: number,
): Forecast {
  return { p50_hours: p50, p85_hours: p85, samples: 8, confidence };
}

test("working hours round to whole hours and use < 1 h for small values", () => {
  expect(formatWorkingHours(12.4)).toBe("12 h");
  expect(formatWorkingHours(12.5)).toBe("13 h");
  expect(formatWorkingHours(0.4)).toBe("< 1 h");
  expect(formatWorkingHours(0)).toBe("< 1 h");
});

test("forecast text covers every confidence and the missing case", () => {
  expect(formatForecast(undefined)).toBe("No forecast yet");
  expect(formatForecast(forecast("low", 12, 18))).toBe(
    "~12 h left (P50) · 18 h cautious (P85) · low confidence",
  );
  expect(formatForecast(forecast("medium", 4, 7))).toBe(
    "~4 h left (P50) · 7 h cautious (P85) · medium confidence",
  );
  expect(formatForecast(forecast("high", 2, 3))).toBe(
    "~2 h left (P50) · 3 h cautious (P85) · high confidence",
  );
  expect(formatForecast(forecast("low", 0.3, 0.8))).toBe(
    "< 1 h left (P50) · < 1 h cautious (P85) · low confidence",
  );
});
