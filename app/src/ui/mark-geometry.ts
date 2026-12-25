import { Path2D } from "nsh";

/** Drawing constants of the A-in-orbit mark, on its 64 × 64 grid. */
export const MARK_LETTER = new Path2D("M17 53 32 13 47 53");
export const MARK_LETTER_SMALL = new Path2D("M15 56 32 9 49 56");
export const MARK_TILT = (-18 * Math.PI) / 180;
export const MARK_ORBIT = { x: 32, y: 38, radiusX: 26, radiusY: 8 } as const;
export const MARK_ORBIT_SMALL = { x: 32, y: 39, radiusX: 28, radiusY: 9 } as const;
export const MARK_DOT_RADIUS = 4.5;
/** Resting position of the dot (angle 0 on the tilted orbit). */
export const MARK_DOT_REST = { x: 56.7, y: 30 } as const;
