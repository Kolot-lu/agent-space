import { Path2D } from "nsh";

const pathCache = new Map<string, Path2D>();

/** Returns a cached Path2D for the given SVG path data. */
export function cachedPath(d: string): Path2D {
  const existing = pathCache.get(d);
  if (existing != null) {
    return existing;
  }
  const next = new Path2D(d);
  pathCache.set(d, next);
  return next;
}
