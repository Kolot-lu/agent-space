import { expect, test } from "nsh/test";
import { normalizePairCode, parsePairLink } from "./pair-link";

const ENDPOINT = "k7q2m9x4t8w1z5c3v6b0n2d4f6g8h1jk";

test("a full link parses code, fingerprint, endpoint and relay", () => {
  const result = parsePairLink(
    `kas://pair?code=abcde-12345&fp=AAAA-BBBB-CCCC-DDDD&iroh=${ENDPOINT}&relay=https%3A%2F%2Frelay.example.invalid`,
  );
  expect(result.ok).toBe(true);
  if (result.ok) {
    expect(result.link.code).toBe("ABCDE-12345");
    expect(result.link.fingerprint).toBe("AAAA-BBBB-CCCC-DDDD");
    expect(result.link.endpointId).toBe(ENDPOINT);
    expect(result.link.relay).toBe("https://relay.example.invalid");
  }
});

test("the link printed by the daemon (code and fingerprint only) is accepted", () => {
  const result = parsePairLink("kas://pair?code=ABCDE-12345&fp=AAAA-BBBB-CCCC-DDDD");
  expect(result.ok).toBe(true);
});

test("a missing or malformed code is rejected without echoing it", () => {
  const missing = parsePairLink("kas://pair?fp=AAAA");
  expect(missing.ok).toBe(false);
  const bad = parsePairLink("kas://pair?code=SECRETUUUU");
  expect(bad.ok).toBe(false);
  if (!bad.ok) {
    expect(bad.error.includes("SECRET")).toBe(false);
  }
});

test("a bad endpoint id is rejected", () => {
  const result = parsePairLink("kas://pair?code=ABCDE-12345&iroh=not%20valid!");
  expect(result.ok).toBe(false);
});

test("the relay must be https", () => {
  const result = parsePairLink(
    `kas://pair?code=ABCDE-12345&iroh=${ENDPOINT}&relay=http%3A%2F%2Frelay.example.invalid`,
  );
  expect(result.ok).toBe(false);
});

test("anything else is not a pairing link", () => {
  expect(parsePairLink("https://example.invalid").ok).toBe(false);
  expect(normalizePairCode("abcde 12345")).toBe("ABCDE-12345");
  expect(normalizePairCode("abc")).toBe(null);
});
