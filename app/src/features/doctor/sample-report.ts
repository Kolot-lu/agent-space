import type { DoctorReport } from "../../generated";

/**
 * Fixture report for headless UI tests (no daemon).
 * Mirrors a mixed-health Doctor payload from the protocol types.
 */
/** Claude ready, Cursor not installed — used by model-settings harnesses. */
export const SAMPLE_CURSOR_NOT_READY_REPORT: DoctorReport = {
  providers: [
    {
      provider: "claude",
      installed: true,
      logged_in: true,
      problems: [],
    },
    {
      provider: "cursor",
      installed: false,
      problems: ["binary not found"],
    },
  ],
  tools: [{ name: "git", installed: true }],
};

export const SAMPLE_DOCTOR_REPORT: DoctorReport = {
  providers: [
    {
      provider: "claude",
      installed: true,
      version: "2.1.4",
      logged_in: true,
      problems: [],
    },
    {
      provider: "cursor",
      installed: true,
      version: "1.6.0",
      logged_in: true,
      problems: [],
    },
    {
      provider: "codex",
      installed: true,
      version: "0.48.0",
      logged_in: false,
      problems: ["not signed in"],
      fix_hint: "codex login",
    },
    {
      provider: "gemini",
      installed: false,
      problems: ["binary not found"],
      fix_hint: "npm install -g @google/gemini-cli",
    },
  ],
  tools: [
    {
      name: "git",
      installed: true,
      version: "2.47.1",
    },
  ],
};
