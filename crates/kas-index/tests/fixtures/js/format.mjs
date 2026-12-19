import { add } from "./math.js";

/** Formats a sum for display. */
export function formatSum(left, right) {
  return String(add(left, right));
}
