/**
 * First grapheme of `name`, uppercased, for monogram tiles.
 * Falls back to "?" when empty.
 */
export function projectMonogramLetter(name: string): string {
  const trimmed = name.trim();
  if (trimmed.length === 0) {
    return "?";
  }
  if (typeof Intl !== "undefined" && "Segmenter" in Intl) {
    const segmenter = new Intl.Segmenter(undefined, { granularity: "grapheme" });
    const first = segmenter.segment(trimmed)[Symbol.iterator]().next().value as
      | { segment: string }
      | undefined;
    const letter = first?.segment ?? "?";
    return letter.toUpperCase();
  }
  const codePoint = Array.from(trimmed)[0];
  return codePoint == null ? "?" : codePoint.toUpperCase();
}
