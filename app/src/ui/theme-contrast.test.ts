import { expect, test } from "nsh/test";
import theme from "./theme.json";

/** Label and fill of every solid button and badge. */
const PAIRS = [
  ["primary-foreground", "primary"],
  ["destructive-foreground", "destructive-solid"],
  ["badge-fg", "s-wait"],
] as const;

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((at) => {
    const value = parseInt(hex.slice(at, at + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}

function contrast(a: string, b: string): number {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high! + 0.05) / (low! + 0.05);
}

test("labels on solid fills reach 4.5:1 in both themes", () => {
  for (const scheme of ["light", "dark"] as const) {
    const vars = theme.cssVars[scheme];
    for (const [label, fill] of PAIRS) {
      const ratio = contrast(vars[label], vars[fill]);
      expect(`${scheme} ${label}: ${ratio >= 4.5 ? "ok" : ratio.toFixed(2)}`).toBe(
        `${scheme} ${label}: ok`,
      );
    }
  }
});
