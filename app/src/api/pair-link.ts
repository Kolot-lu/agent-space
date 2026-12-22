/** What a pasted `kas://pair?...` link carries. */
export type PairLink = {
  /** Pairing code as `XXXXX-XXXXX`. */
  readonly code: string;
  /** Daemon fingerprint for a manual check, when present. */
  readonly fingerprint?: string;
  /** iroh endpoint id, when the link carries one. */
  readonly endpointId?: string;
  /** Custom relay (always https), when present. */
  readonly relay?: string;
};

export type PairLinkResult =
  | { readonly ok: true; readonly link: PairLink }
  | { readonly ok: false; readonly error: string };

const CODE_ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const ENDPOINT_ID = /^[0-9a-zA-Z+/=_-]{16,128}$/;

/** Uppercases and inserts the dash: `abcde12345` → `ABCDE-12345`; null when invalid. */
export function normalizePairCode(raw: string): string | null {
  const compact = raw.replace(/[\s-]/g, "").toUpperCase();
  if (compact.length !== 10) {
    return null;
  }
  for (const ch of compact) {
    if (!CODE_ALPHABET.includes(ch)) {
      return null;
    }
  }
  return `${compact.slice(0, 5)}-${compact.slice(5)}`;
}

/** True when `id` looks like an iroh endpoint id. */
export function isEndpointId(id: string): boolean {
  return ENDPOINT_ID.test(id);
}

/** True for an `https://` URL with a host. */
export function isHttpsUrl(value: string): boolean {
  return /^https:\/\/[^\s/?#]+/i.test(value);
}

function queryOf(text: string): Map<string, string> | null {
  const prefix = "kas://pair?";
  if (!text.toLowerCase().startsWith(prefix)) {
    return null;
  }
  const params = new Map<string, string>();
  for (const part of text.slice(prefix.length).split("&")) {
    const at = part.indexOf("=");
    if (at <= 0) {
      continue;
    }
    try {
      params.set(part.slice(0, at), decodeURIComponent(part.slice(at + 1)));
    } catch {
      return null;
    }
  }
  return params;
}

/** Parses a pasted pairing link; errors are safe to show (never echo the code). */
export function parsePairLink(input: string): PairLinkResult {
  const params = queryOf(input.trim());
  if (params == null) {
    return { ok: false, error: "Not a kas://pair link." };
  }
  const code = normalizePairCode(params.get("code") ?? "");
  if (code == null) {
    return { ok: false, error: "The link has no valid pairing code." };
  }
  const endpointId = params.get("iroh");
  if (endpointId != null && !isEndpointId(endpointId)) {
    return { ok: false, error: "The endpoint id in the link is not valid." };
  }
  const relay = params.get("relay");
  if (relay != null && !isHttpsUrl(relay)) {
    return { ok: false, error: "The relay in the link must be an https URL." };
  }
  const fingerprint = params.get("fp");
  return {
    ok: true,
    link: {
      code,
      ...(fingerprint != null ? { fingerprint } : {}),
      ...(endpointId != null ? { endpointId } : {}),
      ...(relay != null ? { relay } : {}),
    },
  };
}
