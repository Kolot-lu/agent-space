import { appTexts } from "../questions/question-test-texts";

/** Command JSON lines from a harness log, or the empty marker. */
export function commandLog(app: { texts: () => unknown[] }): string {
  const texts = appTexts(app);
  const start = texts.findIndex(
    (text) => text.includes("no-command") || text.includes("{"),
  );
  return texts.slice(Math.max(start, 0)).join("\n");
}
