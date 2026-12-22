const MASK = /‹secret:\s*([^›]+)›/g;

export type SecretMaskPart =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "secret"; readonly name: string };

/** Splits agent output into plain text and `‹secret: NAME›` chips. */
export function splitSecretMasks(text: string): SecretMaskPart[] {
  const parts: SecretMaskPart[] = [];
  let last = 0;
  for (const match of text.matchAll(MASK)) {
    const index = match.index ?? 0;
    if (index > last) {
      parts.push({ kind: "text", text: text.slice(last, index) });
    }
    parts.push({ kind: "secret", name: (match[1] ?? "").trim() });
    last = index + match[0].length;
  }
  if (last < text.length) {
    parts.push({ kind: "text", text: text.slice(last) });
  }
  return parts.length > 0 ? parts : [{ kind: "text", text }];
}

/** True when `text` contains a masked secret chip. */
export function hasSecretMask(text: string): boolean {
  MASK.lastIndex = 0;
  return MASK.test(text);
}

/** Wraps masks in backticks so Markdown renderers keep them visible. */
export function wrapSecretMasks(text: string): string {
  MASK.lastIndex = 0;
  return text.replace(MASK, (match) => `\`${match}\``);
}
