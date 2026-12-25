/** Row label helpers for changeset items. */

export function copyAttachmentLabel(
  name: string,
  repo: string,
  target: string,
  overwrite: boolean,
): string {
  let label = `Copy ${name} into ${repo}/${target}`;
  if (overwrite) {
    label += " (overwrites files)";
  }
  if (target.split(/[/\\]/).some((part) => part.startsWith("."))) {
    label += " (hidden folder)";
  }
  return label;
}

export function roleModelLabel(
  role: string,
  choice: { readonly provider: string; readonly model: string } | null,
): string {
  if (choice == null) {
    return `Clear model for ${role}`;
  }
  return `${role}: ${choice.provider} / ${choice.model}`;
}

/** Last path segment of a repo-relative file. */
export function fileName(relative: string): string {
  return relative.split(/[/\\]/).pop() || relative;
}
