import { expect, test } from "nsh/test";
import type { Agent, TokenUsage } from "../../generated";
import {
  formatTokenCount,
  formatTokenUsageDetail,
  projectTokens,
  totalTokens,
} from "./token-format";

const EMPTY: TokenUsage = {
  input: 0,
  output: 0,
  cache_read: 0,
  cache_write: 0,
};

test("formatTokenCount matches the compact table", () => {
  expect(formatTokenCount(0)).toBe("0");
  expect(formatTokenCount(950)).toBe("950");
  expect(formatTokenCount(12_400)).toBe("12.4k");
  expect(formatTokenCount(384_000)).toBe("384k");
  expect(formatTokenCount(1_200_000)).toBe("1.2M");
  expect(formatTokenCount(12_000_000)).toBe("12M");
});

test("formatTokenCount keeps one decimal below the unit threshold", () => {
  expect(formatTokenCount(1_000)).toBe("1k");
  expect(formatTokenCount(9_900)).toBe("9.9k");
  expect(formatTokenCount(52_000)).toBe("52k");
  expect(formatTokenCount(99_400)).toBe("99.4k");
  expect(formatTokenCount(9_900_000)).toBe("9.9M");
});

test("totalTokens sums the four usage fields", () => {
  expect(totalTokens(EMPTY)).toBe(0);
  expect(
    totalTokens({
      input: 384_000,
      output: 52_000,
      cache_read: 724_000,
      cache_write: 40_000,
    }),
  ).toBe(1_200_000);
});

test("projectTokens sums every agent", () => {
  const agents = [
    agentWith({ ...EMPTY, input: 1_200_000 }),
    agentWith({ ...EMPTY, output: 900_000 }),
  ];
  expect(projectTokens(agents)).toBe(2_100_000);
  expect(projectTokens([])).toBe(0);
});

test("formatTokenUsageDetail omits zero parts", () => {
  expect(
    formatTokenUsageDetail({
      input: 384_000,
      output: 52_000,
      cache_read: 1_100_000,
      cache_write: 40_000,
    }),
  ).toBe("384k in · 52k out · 1.1M cache read · 40k cache write");
  expect(formatTokenUsageDetail({ ...EMPTY, input: 950 })).toBe("950 in");
  expect(formatTokenUsageDetail(EMPTY)).toBe("");
});

function agentWith(usage: TokenUsage): Agent {
  return {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    project_id: "11111111-1111-4111-8111-111111111111",
    name: "frontend",
    role: "frontend",
    kind: "worker",
    model: { provider: "cursor", model: "gpt-5" },
    permission_mode: "manual",
    status: { type: "running" },
    token_usage: usage,
  };
}
