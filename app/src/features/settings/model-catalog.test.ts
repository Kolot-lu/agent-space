import { expect, test } from "nsh/test";
import type { ModelOption } from "../../generated";
import {
  PROVIDER_SELECT_MAX_HEIGHT,
  estimateProviderListHeight,
} from "../../ui/provider-select";
import {
  coordinatorProviders,
  modelLabel,
  modelOptionLabels,
  modelPrimaryTitle,
  normalizeChoice,
  splitModelId,
} from "./model-catalog";
import { SAMPLE_CATALOG_PROVIDERS, SAMPLE_MODELS, SAMPLE_PROVIDERS } from "./sample-models";
import { availableProviders, plannedProviders } from "../../ui/provider-logo";

const CLAUDE: readonly ModelOption[] = SAMPLE_MODELS.claude ?? [];
const CURSOR: readonly ModelOption[] = SAMPLE_MODELS.cursor ?? [];

const MODEL_LABEL_CASES: readonly {
  readonly id: string;
  readonly models: readonly ModelOption[] | null;
  readonly expected: string;
}[] = [
  { id: "default[]", models: CURSOR, expected: "Auto" },
  { id: "default[]", models: null, expected: "default" },
  { id: "default[]", models: [], expected: "default" },
  {
    id: "grok-4.7[context=256k,reasoning_effort=high,fast=true]",
    models: CURSOR,
    expected: "Grok 4.7",
  },
  {
    id: "grok-4.7[context=256k]",
    models: null,
    expected: "grok-4.7",
  },
  { id: "composer", models: CURSOR, expected: "composer" },
  { id: "opus", models: CLAUDE, expected: "opus" },
  { id: "plain", models: null, expected: "plain" },
];

test("coordinatorProviders keeps only providers that support MCP", () => {
  expect(coordinatorProviders(SAMPLE_PROVIDERS).map((provider) => provider.id)).toEqual([
    "claude",
    "cursor",
  ]);
  expect(coordinatorProviders([]).map((provider) => provider.id)).toEqual([]);
});

test("splitModelId never surfaces empty brackets", () => {
  expect(splitModelId("default[]")).toEqual({ base: "default", params: null });
  expect(
    splitModelId("grok-4.7[context=256k,reasoning_effort=high,fast=true]"),
  ).toEqual({
    base: "grok-4.7",
    params: "context=256k,reasoning_effort=high,fast=true",
  });
});

test("model labels prefer display_name and disambiguate with params", () => {
  expect(modelPrimaryTitle({ id: "default[]", display_name: "Auto", reasoning_efforts: [] })).toBe(
    "Auto",
  );
  expect(modelPrimaryTitle({ id: "opus", reasoning_efforts: [] })).toBe("opus");
  const labels = modelOptionLabels(CURSOR);
  expect(labels.get("default[]")).toEqual({ title: "Auto" });
  expect(labels.get("grok-4.7[context=256k,reasoning_effort=high,fast=true]")).toEqual({
    title: "Grok 4.7",
    detail: "context=256k,reasoning_effort=high,fast=true",
  });
  expect(labels.get("composer")).toEqual({ title: "composer" });
});

test("modelLabel uses catalog display names and strips options when missing", () => {
  for (const row of MODEL_LABEL_CASES) {
    expect(modelLabel(row.id, row.models)).toBe(row.expected);
  }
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

test("provider select list height hits the design max with the full catalog", () => {
  const available = availableProviders(SAMPLE_CATALOG_PROVIDERS).length;
  const planned = plannedProviders(SAMPLE_CATALOG_PROVIDERS).length;
  expect(planned).toBe(10);
  expect(estimateProviderListHeight(available, planned)).toBe(PROVIDER_SELECT_MAX_HEIGHT);
  expect(estimateProviderListHeight(2, 1)).toBeLessThan(PROVIDER_SELECT_MAX_HEIGHT);
});
