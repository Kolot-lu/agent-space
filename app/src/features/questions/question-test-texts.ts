/** Flattens headless app texts for assertions. */
export function appTexts(app: { texts: () => unknown[] }): string[] {
  return app.texts().map((item) => String(item));
}
