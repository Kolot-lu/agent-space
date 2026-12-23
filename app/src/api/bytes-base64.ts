const B64 =
  "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/**
 * Encodes raw bytes as standard base64 (no line breaks).
 */
export function bytesToBase64(bytes: Uint8Array): string {
  let out = "";
  for (let i = 0; i < bytes.length; i += 3) {
    const a = bytes[i]!;
    const hasB = i + 1 < bytes.length;
    const hasC = i + 2 < bytes.length;
    const b = hasB ? bytes[i + 1]! : 0;
    const c = hasC ? bytes[i + 2]! : 0;
    const triple = (a << 16) | (b << 8) | c;
    out += B64[(triple >> 18) & 63];
    out += B64[(triple >> 12) & 63];
    out += hasB ? B64[(triple >> 6) & 63]! : "=";
    out += hasC ? B64[triple & 63]! : "=";
  }
  return out;
}

const B64_INDEX: Readonly<Record<string, number>> = Object.fromEntries(
  [...B64].map((char, index) => [char, index]),
);

/**
 * Decodes standard base64 (padding optional, no line breaks) into raw bytes.
 * Throws on a character outside the base64 alphabet.
 */
export function base64ToBytes(text: string): Uint8Array {
  const clean = text.replace(/=+$/, "");
  const out = new Uint8Array(Math.floor((clean.length * 3) / 4));
  let written = 0;
  for (let i = 0; i < clean.length; i += 4) {
    let triple = 0;
    const group = Math.min(4, clean.length - i);
    for (let j = 0; j < 4; j += 1) {
      const value = j < group ? B64_INDEX[clean[i + j]!] : 0;
      if (value === undefined) {
        throw new Error("invalid base64 character");
      }
      triple = (triple << 6) | value;
    }
    if (written < out.length) out[written++] = (triple >> 16) & 255;
    if (written < out.length) out[written++] = (triple >> 8) & 255;
    if (written < out.length) out[written++] = triple & 255;
  }
  return out;
}
