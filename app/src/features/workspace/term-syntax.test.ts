import { describe, expect, test } from "nsh/test";
import { highlightCodeInlines } from "./term-syntax";

describe("highlightCodeInlines", () => {
  test("marks keywords and numbers and concatenates to the source", () => {
    const code = "export const answer = 42";
    const spans = highlightCodeInlines(code);
    const plain = spans
      .map((span) => {
        if (span.type === "text") {
          return span.text;
        }
        if (span.type === "textStyle") {
          return span.content
            .map((inner) => (inner.type === "text" ? inner.text : ""))
            .join("");
        }
        return "";
      })
      .join("");
    expect(plain).toBe(code);
    expect(spans.some((s) => s.type === "textStyle")).toBe(true);
  });
});
