import { expect, test } from "nsh/test";
import type { ProviderInfo } from "../../generated";
import {
  CATALOG_PROVIDER_IDS,
  LOGO_MARKS,
  LOGO_MARK_IDS,
  MONOCHROME_FILL_TOKEN,
  availableProviders,
  displayNameOf,
  logoMark,
  markFill,
  monogramLetter,
  plannedProviders,
} from "./index";

const CATALOG: readonly ProviderInfo[] = [
  {
    id: "claude",
    display_name: "Claude Code",
    supports_mcp: true,
    availability: "available",
  },
  {
    id: "cursor",
    display_name: "Cursor Agent",
    supports_mcp: true,
    availability: "available",
  },
  {
    id: "codex",
    display_name: "Codex CLI",
    supports_mcp: false,
    availability: "planned",
  },
  {
    id: "opencode",
    display_name: "opencode",
    supports_mcp: false,
    availability: "planned",
  },
];

test("available and planned groups keep catalog order", () => {
  expect(availableProviders(CATALOG).map((provider) => provider.id)).toEqual([
    "claude",
    "cursor",
  ]);
  expect(plannedProviders(CATALOG).map((provider) => provider.id)).toEqual([
    "codex",
    "opencode",
  ]);
});

test("unknown ids use a monogram letter from the display name", () => {
  expect(logoMark("unknown")).toBe(null);
  expect(monogramLetter("Pi")).toBe("P");
  expect(monogramLetter(" opencode")).toBe("O");
  expect(displayNameOf("missing", CATALOG)).toBe("missing");
});

test("every catalog id resolves to a logo mark or an explicit monogram", () => {
  expect([...CATALOG_PROVIDER_IDS]).toHaveLength(12);
  for (const id of CATALOG_PROVIDER_IDS) {
    const mark = logoMark(id);
    if (mark == null) {
      expect(monogramLetter(id)).toMatch(/^[A-Z]$/);
    } else {
      expect(mark.d.length).toBeGreaterThan(0);
      expect(mark.source.length).toBeGreaterThan(0);
      expect(mark.license.length).toBeGreaterThan(0);
    }
  }
  for (const id of LOGO_MARK_IDS) {
    expect(logoMark(id)).not.toBe(null);
  }
});

test("every monochrome mark resolves to the foreground token", () => {
  const marks = Object.values(LOGO_MARKS);
  const monochrome = marks.filter((mark) => mark.monochrome === true);
  expect(monochrome.map((mark) => markFill(mark))).toEqual(
    monochrome.map(() => MONOCHROME_FILL_TOKEN),
  );
  expect(monochrome.length).toBeGreaterThan(0);
  expect(markFill(LOGO_MARKS.claude)).toBe(LOGO_MARKS.claude.fill);
  expect(logoMark("codex")).toBe(null);
  expect(monogramLetter("Codex CLI")).toBe("C");
});
