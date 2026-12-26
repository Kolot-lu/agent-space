import type { ChipMenuOption } from "./chip-menu";

/** Design max height of the open menu box. */
export const CHIP_MENU_MAX_HEIGHT = 320;
/** Smallest height the menu shrinks to when the window is short. */
export const CHIP_MENU_MIN_HEIGHT = 96;
/** Popup padding (`p-1`) on each side. */
const POPUP_PAD = 4;
const ROW_GAP = 2;
const ROW_LABEL = 30;
const ROW_WITH_HINT = 46;
const WINDOW_MARGIN = 8;

function hasHint(option: ChipMenuOption): boolean {
  return option.hint != null && option.hint !== "";
}

/** Estimated height of one option row. */
export function chipMenuRowHeight(option: ChipMenuOption): number {
  return hasHint(option) ? ROW_WITH_HINT : ROW_LABEL;
}

/** Estimated height of every row plus gaps. */
export function chipMenuContentHeight(
  options: readonly ChipMenuOption[],
): number {
  if (options.length === 0) {
    return 0;
  }
  const rows = options.reduce((sum, option) => sum + chipMenuRowHeight(option), 0);
  return rows + ROW_GAP * (options.length - 1);
}

/** Popup frame as the overlay reports it (window coordinates). */
export type ChipMenuFrame = {
  readonly y: number;
  readonly height: number;
};

/**
 * Popup max height. The reported room next to the chip can exceed the window, so the
 * frame is checked too: whatever sticks out past the window edge (minus a margin)
 * is taken off the current height. At most the design max, at least a few rows.
 */
export function chipMenuMaxHeight(
  roomHeight: number | undefined,
  frame?: ChipMenuFrame,
  windowHeight?: number,
): number {
  let next = CHIP_MENU_MAX_HEIGHT;
  if (roomHeight != null && !Number.isNaN(roomHeight)) {
    next = Math.min(next, Math.floor(roomHeight) - WINDOW_MARGIN);
  }
  if (frame != null && windowHeight != null) {
    const above = Math.max(0, WINDOW_MARGIN - frame.y);
    const below = Math.max(0, frame.y + frame.height - (windowHeight - WINDOW_MARGIN));
    next = Math.min(next, Math.floor(frame.height - above - below));
  }
  return Math.max(CHIP_MENU_MIN_HEIGHT, next);
}

/** Scroll viewport height: content height capped by the popup max height. */
export function chipMenuViewportHeight(
  options: readonly ChipMenuOption[],
  maxHeight: number,
): number {
  return Math.min(chipMenuContentHeight(options), maxHeight - 2 * POPUP_PAD);
}

/**
 * New scroll offset that brings row `index` fully into view, or `null` when it
 * already is.
 */
export function chipMenuRevealOffset(
  options: readonly ChipMenuOption[],
  index: number,
  scrollY: number,
  viewportHeight: number,
): number | null {
  const option = options[index];
  if (option == null) {
    return null;
  }
  let top = 0;
  for (let i = 0; i < index; i += 1) {
    top += chipMenuRowHeight(options[i] as ChipMenuOption) + ROW_GAP;
  }
  const bottom = top + chipMenuRowHeight(option);
  if (top < scrollY) {
    return top;
  }
  if (bottom > scrollY + viewportHeight) {
    return bottom - viewportHeight;
  }
  return null;
}

/** Next active index for a navigation key; `null` for other keys. */
export function chipMenuNextIndex(
  key: string,
  current: number,
  length: number,
): number | null {
  if (length === 0) {
    return null;
  }
  if (key === "ArrowDown") {
    return Math.min(length - 1, current + 1);
  }
  if (key === "ArrowUp") {
    return Math.max(0, current - 1);
  }
  if (key === "Home") {
    return 0;
  }
  if (key === "End") {
    return length - 1;
  }
  return null;
}
