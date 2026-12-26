import { expect, test } from "nsh/test";
import { contextMeter, formatContextTokens } from "./context-meter";

test("formatContextTokens uses K and M", () => {
  expect(formatContextTokens(0)).toBe("0");
  expect(formatContextTokens(950)).toBe("950");
  expect(formatContextTokens(39_491)).toBe("39K");
  expect(formatContextTokens(144_000)).toBe("144K");
  expect(formatContextTokens(1_000_000)).toBe("1M");
  expect(formatContextTokens(1_500_000)).toBe("1.5M");
});

test("contextMeter reports occupancy and the tooltip explains it", () => {
  const meter = contextMeter({ used_tokens: 144_000, window_tokens: 400_000 });
  expect(meter?.label).toBe("144K / 400K");
  expect(meter?.percent).toBe(36);
  expect(meter?.tone).toBe("default");
  expect(meter?.tooltip).toContain("not the tokens billed");
});

test("contextMeter turns warning at 80% and danger at 95%", () => {
  expect(contextMeter({ used_tokens: 79, window_tokens: 100 })?.tone).toBe("default");
  expect(contextMeter({ used_tokens: 80, window_tokens: 100 })?.tone).toBe("warn");
  expect(contextMeter({ used_tokens: 94, window_tokens: 100 })?.tone).toBe("warn");
  expect(contextMeter({ used_tokens: 95, window_tokens: 100 })?.tone).toBe("fail");
  expect(contextMeter({ used_tokens: 250, window_tokens: 100 })?.percent).toBe(100);
});

test("contextMeter falls back to the catalog window, then hides", () => {
  expect(contextMeter({ used_tokens: 50, window_tokens: 0 }, 200)?.label).toBe("50 / 200");
  expect(contextMeter({ used_tokens: 50, window_tokens: 100 }, 200)?.label).toBe("50 / 100");
  expect(contextMeter({ used_tokens: 50, window_tokens: 0 }, null)).toBeNull();
  expect(contextMeter({ used_tokens: 50, window_tokens: 0 })).toBeNull();
  expect(contextMeter(undefined, 200)).toBeNull();
});
