/**
 * English count label: `1 file` / `3 files`.
 */
export function countLabel(
  count: number,
  singular: string,
  pluralForm: string,
): string {
  return `${count} ${count === 1 ? singular : pluralForm}`;
}
