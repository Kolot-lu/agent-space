import { expect, test } from "nsh/test";
import { gaugeTone } from "./resource-gauge";

test("gaugeTone stays default below 85", () => {
  expect(gaugeTone(0)).toBe("default");
  expect(gaugeTone(84)).toBe("default");
});

test("gaugeTone warns at 85 and fails at 95", () => {
  expect(gaugeTone(85)).toBe("warn");
  expect(gaugeTone(94)).toBe("warn");
  expect(gaugeTone(95)).toBe("fail");
  expect(gaugeTone(100)).toBe("fail");
});
