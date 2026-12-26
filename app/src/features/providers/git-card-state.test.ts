import { describe, expect, test } from "nsh/test";
import type { GitSetupDto } from "../../generated";
import {
  gitCardPill,
  gitCardState,
  identityIsValid,
  validateGitIdentity,
  type GitCardInputs,
} from "./git-card-state";

const missing: GitSetupDto = { installed: false, install: { kind: "installer" } };
const noIdentity: GitSetupDto = { ...missing, installed: true, version: "2.47.1" };
const ready: GitSetupDto = { ...noIdentity, name: "Dev", email: "dev@example.com" };

const inputs = (over: Partial<GitCardInputs>): GitCardInputs => ({
  setup: missing,
  loading: false,
  installing: false,
  skipped: false,
  editing: false,
  ...over,
});

describe("gitCardState", () => {
  test("no answer yet is checking, never not installed", () => {
    expect(gitCardState(inputs({ setup: null, loading: true }))).toBe("checking");
    expect(gitCardState(inputs({ setup: null, loading: false }))).toBe("unknown");
  });
  test("missing git is not installed, installing or skipped", () => {
    expect(gitCardState(inputs({}))).toBe("not_installed");
    expect(gitCardState(inputs({ installing: true }))).toBe("installing");
    expect(gitCardState(inputs({ skipped: true }))).toBe("skipped");
    expect(gitCardState(inputs({ skipped: true, installing: true }))).toBe("installing");
  });
  test("installed git without both identity fields needs a name", () => {
    expect(gitCardState(inputs({ setup: noIdentity }))).toBe("no_identity");
    expect(gitCardState(inputs({ setup: { ...ready, email: "" } }))).toBe("no_identity");
  });
  test("a full identity is ready until the user edits it", () => {
    expect(gitCardState(inputs({ setup: ready }))).toBe("ready");
    expect(gitCardState(inputs({ setup: ready, editing: true }))).toBe("no_identity");
  });
  test("installed git ignores skipped and installing flags", () => {
    expect(gitCardState(inputs({ setup: ready, skipped: true, installing: true }))).toBe("ready");
  });
});

describe("gitCardPill", () => {
  test("every state has a label", () => {
    expect(gitCardPill("not_installed")).toEqual({ status: "failed", label: "Not installed" });
    expect(gitCardPill("installing").label).toBe("Installing");
    expect(gitCardPill("no_identity").label).toBe("Needs your name");
    expect(gitCardPill("ready")).toEqual({ status: "done", label: "Ready" });
    expect(gitCardPill("skipped").label).toBe("Skipped");
    expect(gitCardPill("checking").label).toBe("Checking…");
  });
});

describe("validateGitIdentity", () => {
  test("accepts a name and an email with @", () => {
    expect(identityIsValid(validateGitIdentity(" Dev ", "dev@example.com"))).toBe(true);
  });
  test("names the empty name and the bad email", () => {
    const errors = validateGitIdentity("  ", "dev");
    expect(errors.name).toBe("Enter your name");
    expect(errors.email).toContain("email");
    expect(identityIsValid(errors)).toBe(false);
  });
  test("rejects half emails and spaces", () => {
    for (const mail of ["", "@example.com", "dev@", "d ev@example.com"]) {
      expect(validateGitIdentity("Dev", mail).email).toBeDefined();
    }
  });
});
