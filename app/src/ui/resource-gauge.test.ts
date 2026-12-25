import { expect, open, test } from "nsh/test";
import { appTexts } from "../features/questions/question-test-texts";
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

test("gauge follows a changed percent while mounted", async () => {
  const app = await open("./resource-gauge-harness.tsx", {
    platform: "macos",
    width: 400,
    height: 300,
  });
  await app.waitFor("id:gauge-value");
  expect(appTexts(app).join("\n")).toContain("40%");
  await app.press("id:gauge-raise");
  expect(appTexts(app).join("\n")).toContain("90%");
});
