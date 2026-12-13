import { expect, test } from "nsh/test";
import type { ModelOption } from "../../generated";
import { coordinatorProviders, normalizeChoice } from "./model-catalog";
import { SAMPLE_MODELS, SAMPLE_PROVIDERS } from "./sample-models";

const CLAUDE: readonly ModelOption[] = SAMPLE_MODELS.claude ?? [];
const CURSOR: readonly ModelOption[] = SAMPLE_MODELS.cursor ?? [];

test("coordinatorProviders keeps only providers that support MCP", () => {
  expect(coordinatorProviders(SAMPLE_PROVIDERS).map((provider) => provider.id)).toEqual([
    "claude",
    "cursor",
  ]);
  expect(coordinatorProviders([]).map((provider) => provider.id)).toEqual([]);
});

test("normalizeChoice drops a reasoning effort the model does not support", () => {
  expect(
    normalizeChoice(
      { provider: "claude", model: "sonnet", reasoning_effort: "high" },
      CLAUDE,
    ),
  ).toEqual({ provider: "claude", model: "sonnet" });
});

test("normalizeChoice keeps a reasoning effort the model supports", () => {
  expect(
    normalizeChoice(
      { provider: "claude", model: "opus", reasoning_effort: "high" },
      CLAUDE,
    ),
  ).toEqual({ provider: "claude", model: "opus", reasoning_effort: "high" });
});

test("normalizeChoice picks the first model when the choice is missing", () => {
  expect(
    normalizeChoice(
      { provider: "cursor", model: "missing", reasoning_effort: "high" },
      CURSOR,
    ),
  ).toEqual({ provider: "cursor", model: "gpt-5" });
});

test("normalizeChoice keeps an effort the replacement model supports", () => {
  expect(
    normalizeChoice(
      { provider: "claude", model: "missing", reasoning_effort: "low" },
      CLAUDE,
    ),
  ).toEqual({ provider: "claude", model: "opus", reasoning_effort: "low" });
});

test("normalizeChoice leaves the choice when the catalog is empty", () => {
  const choice = { provider: "claude", model: "opus", reasoning_effort: "high" };
  expect(normalizeChoice(choice, [])).toEqual(choice);
});
