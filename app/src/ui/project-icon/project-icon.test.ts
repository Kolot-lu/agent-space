import { expect, test } from "nsh/test";
import { iconColorTint, ICON_COLOR_TINTS } from "../icon-colors";
import { projectMonogramLetter } from "./monogram";

test("projectMonogramLetter takes the first grapheme uppercased", () => {
  expect(projectMonogramLetter("shop-api")).toBe("S");
  expect(projectMonogramLetter("  landing")).toBe("L");
  expect(projectMonogramLetter("")).toBe("?");
  expect(projectMonogramLetter("🚀rocket")).toBe("🚀");
});

test("ICON_COLOR_TINTS covers every protocol color", () => {
  const colors = Object.keys(ICON_COLOR_TINTS);
  expect(colors.length).toBe(10);
  expect(iconColorTint("green", "light")).toContain("47,158,68");
  expect(iconColorTint("blue", "dark")).toContain("90,162,255");
});
