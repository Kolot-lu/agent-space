import { expect, test } from "nsh/test";
import type { ChipMenuOption } from "./chip-menu";
import {
  CHIP_MENU_MAX_HEIGHT,
  CHIP_MENU_MIN_HEIGHT,
  chipMenuContentHeight,
  chipMenuMaxHeight,
  chipMenuNextIndex,
  chipMenuRevealOffset,
  chipMenuViewportHeight,
} from "./chip-menu-layout";

const OPTIONS: ChipMenuOption[] = Array.from({ length: 13 }, (_, i) => ({
  value: `m${i}`,
  label: `Model ${i}`,
}));

test("max height follows the room, within the design bounds", () => {
  expect(chipMenuMaxHeight(undefined)).toBe(CHIP_MENU_MAX_HEIGHT);
  expect(chipMenuMaxHeight(900)).toBe(CHIP_MENU_MAX_HEIGHT);
  expect(chipMenuMaxHeight(200)).toBe(192);
  expect(chipMenuMaxHeight(20)).toBe(CHIP_MENU_MIN_HEIGHT);
});

test("max height trims what sticks out of the window", () => {
  // Opens upward, 30 px above the top edge, though the reported room is huge.
  expect(chipMenuMaxHeight(839, { y: -30, height: 320 }, 360)).toBe(282);
  // Opens downward past the bottom edge.
  expect(chipMenuMaxHeight(839, { y: 100, height: 320 }, 360)).toBe(252);
  // Fully inside: unchanged.
  expect(chipMenuMaxHeight(839, { y: 20, height: 200 }, 600)).toBe(200);
});

test("viewport is the content when it fits, else the capped room", () => {
  expect(chipMenuViewportHeight(OPTIONS.slice(0, 2), 320)).toBe(
    chipMenuContentHeight(OPTIONS.slice(0, 2)),
  );
  expect(chipMenuViewportHeight(OPTIONS, 320)).toBe(312);
  expect(chipMenuContentHeight(OPTIONS)).toBeGreaterThan(312);
});

test("reveal scrolls only when the active row leaves the viewport", () => {
  expect(chipMenuRevealOffset(OPTIONS, 0, 0, 100)).toBe(null);
  expect(chipMenuRevealOffset(OPTIONS, 5, 0, 100)).toBe(5 * 32 + 30 - 100);
  expect(chipMenuRevealOffset(OPTIONS, 1, 100, 100)).toBe(32);
  expect(chipMenuRevealOffset(OPTIONS, 99, 0, 100)).toBe(null);
});

test("navigation keys clamp at both ends", () => {
  expect(chipMenuNextIndex("ArrowDown", 12, 13)).toBe(12);
  expect(chipMenuNextIndex("ArrowUp", 0, 13)).toBe(0);
  expect(chipMenuNextIndex("End", 0, 13)).toBe(12);
  expect(chipMenuNextIndex("Home", 7, 13)).toBe(0);
  expect(chipMenuNextIndex("x", 1, 13)).toBe(null);
  expect(chipMenuNextIndex("ArrowDown", 0, 0)).toBe(null);
});
