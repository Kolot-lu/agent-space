import type {
  RecordVersion,
  RulePairIssue,
  RuleView,
  StaleRule,
} from "../src/generated";
import { PLAN_IDS } from "./plan-sample";

export const RULES_NOW_MS = Date.parse("2026-12-20T12:00:00Z");

const DAY = 86_400_000;

export const RULE_IDS = {
  squash: "50000000-0000-4000-8000-000000000001",
  thiserror: "50000000-0000-4000-8000-000000000002",
  cargo: "50000000-0000-4000-8000-000000000003",
  frontend: "50000000-0000-4000-8000-000000000004",
  money: "50000000-0000-4000-8000-000000000005",
  commit: "50000000-0000-4000-8000-000000000006",
  advice: "50000000-0000-4000-8000-000000000007",
  mergeKeep: "50000000-0000-4000-8000-000000000008",
  proposedE2e: "50000000-0000-4000-8000-000000000011",
  proposedHandlers: "50000000-0000-4000-8000-000000000012",
  staleCart: "50000000-0000-4000-8000-000000000021",
  staleReqwest: "50000000-0000-4000-8000-000000000022",
  retiredHook: "50000000-0000-4000-8000-000000000031",
} as const;

function rule(partial: RuleView): RuleView {
  return partial;
}

export function sampleActiveRules(): RuleView[] {
  return [
    rule({
      record_id: RULE_IDS.thiserror,
      title: "Use thiserror in libraries, anyhow only in the daemon",
      body: "Libraries return thiserror types. anyhow stays in the daemon.",
      tags: ["code"],
      status: "active",
      scope: { type: "glob", value: "crates/**" },
      source: "coordinator",
      proposed_by: { type: "user" },
      enforced_by: [
        { kind: "lint_config", reference: "clippy.toml" },
        { kind: "ci_step", reference: ".github/workflows/ci.yml#clippy" },
      ],
      last_matched_at: RULES_NOW_MS - 3 * DAY,
      created_at: RULES_NOW_MS - 24 * DAY,
      updated_at: RULES_NOW_MS - 17 * DAY,
    }),
    rule({
      record_id: RULE_IDS.squash,
      title: "Squash-merge task branches into main",
      body: "Keep history linear on main.",
      tags: ["git"],
      status: "active",
      scope: { type: "project" },
      source: "user",
      proposed_by: { type: "user" },
      enforced_by: [{ kind: "git_hook", reference: "pre-commit" }],
      last_matched_at: RULES_NOW_MS - DAY,
      created_at: RULES_NOW_MS - 22 * DAY,
      updated_at: RULES_NOW_MS - 22 * DAY,
    }),
    rule({
      record_id: RULE_IDS.cargo,
      title: "Run cargo test -p <crate> before completing a task",
      body: "The crate tests must pass before Review.",
      tags: ["tests"],
      status: "active",
      scope: { type: "role", value: "backend" },
      source: "correction",
      proposed_by: { type: "user" },
      enforced_by: [{ kind: "daemon", reference: "tests_pass" }],
      last_matched_at: RULES_NOW_MS - DAY,
      created_at: RULES_NOW_MS - 14 * DAY,
      updated_at: RULES_NOW_MS - 14 * DAY,
    }),
    rule({
      record_id: RULE_IDS.frontend,
      title: "Frontend uses only primitives from app/src/ui/",
      body: "Screens compose the ui layer.",
      tags: ["code"],
      status: "active",
      scope: { type: "role", value: "frontend" },
      source: "import",
      proposed_by: { type: "user" },
      enforced_by: [],
      last_matched_at: RULES_NOW_MS - DAY,
      created_at: RULES_NOW_MS - 11 * DAY,
      updated_at: RULES_NOW_MS - 11 * DAY,
    }),
    rule({
      record_id: RULE_IDS.money,
      title: "Money is integer cents plus an ISO 4217 currency",
      body: "No floating amounts on the wire.",
      tags: ["code"],
      status: "active",
      scope: { type: "module", value: PLAN_IDS.ordersApi },
      source: "coordinator",
      proposed_by: { type: "user" },
      enforced_by: [
        { kind: "ci_step", reference: ".github/workflows/ci.yml#contracts" },
      ],
      created_at: RULES_NOW_MS - 19 * DAY,
      updated_at: RULES_NOW_MS - 19 * DAY,
    }),
    rule({
      record_id: RULE_IDS.advice,
      title: "Never log request bodies under /payments",
      body: "Payment payloads stay out of logs.",
      tags: ["security"],
      status: "active",
      scope: { type: "glob", value: "crates/payments/**" },
      source: "user",
      proposed_by: { type: "user" },
      enforced_by: [],
      created_at: RULES_NOW_MS - 10 * DAY,
      updated_at: RULES_NOW_MS - 10 * DAY,
    }),
    rule({
      record_id: RULE_IDS.mergeKeep,
      title: "Keep merge commits on release branches",
      body: "release/* keeps merge commits.",
      tags: ["git"],
      status: "active",
      scope: { type: "glob", value: "release/*" },
      source: "import",
      proposed_by: { type: "user" },
      enforced_by: [],
      created_at: RULES_NOW_MS - 9 * DAY,
      updated_at: RULES_NOW_MS - 9 * DAY,
    }),
    rule({
      record_id: RULE_IDS.staleCart,
      title: "Cart totals are computed on the client",
      body: "Legacy cart glob.",
      tags: ["code"],
      status: "active",
      scope: { type: "glob", value: "crates/legacy-cart/**" },
      source: "import",
      proposed_by: { type: "user" },
      enforced_by: [],
      last_matched_at: RULES_NOW_MS - 60 * DAY,
      created_at: RULES_NOW_MS - 80 * DAY,
      updated_at: RULES_NOW_MS - 80 * DAY,
    }),
    rule({
      record_id: RULE_IDS.staleReqwest,
      title: "Use reqwest with rustls-tls only",
      body: "No native TLS.",
      tags: ["code"],
      status: "active",
      scope: { type: "project" },
      source: "user",
      proposed_by: { type: "user" },
      enforced_by: [],
      last_matched_at: RULES_NOW_MS - 63 * DAY,
      created_at: RULES_NOW_MS - 90 * DAY,
      updated_at: RULES_NOW_MS - 90 * DAY,
    }),
  ];
}

export function sampleProposedRules(): RuleView[] {
  return [
    {
      record_id: RULE_IDS.proposedE2e,
      title: "Never start e2e tests while another heavy suite runs",
      body: "Queue e2e behind cargo test.",
      tags: ["tests"],
      status: "proposed",
      scope: { type: "project" },
      source: "coordinator",
      reason:
        "From repeated correction: e2e was stopped while cargo test was running.",
      proposed_by: {
        type: "agent",
        id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
      },
      enforced_by: [],
      created_at: RULES_NOW_MS - 2 * 3_600_000,
      updated_at: RULES_NOW_MS - 2 * 3_600_000,
    },
    {
      record_id: RULE_IDS.proposedHandlers,
      title: "Handlers return Result, never a bare StatusCode",
      body: "HTTP handlers return a typed error.",
      tags: ["code", "review"],
      status: "proposed",
      scope: { type: "module", value: PLAN_IDS.ordersApi },
      source: "correction",
      reason: "Same review comment 3 times.",
      proposed_by: { type: "system" },
      enforced_by: [],
      created_at: RULES_NOW_MS - DAY,
      updated_at: RULES_NOW_MS - DAY,
    },
  ];
}

export function sampleConflicts(active: readonly RuleView[]): RulePairIssue[] {
  const squash = active.find((item) => item.record_id === RULE_IDS.squash);
  const keep = active.find((item) => item.record_id === RULE_IDS.mergeKeep);
  if (squash == null || keep == null) {
    return [];
  }
  return [
    {
      kind: "conflict",
      a: squash,
      b: keep,
      similarity: 0.42,
    },
  ];
}

export function sampleRetiredRule(): RuleView {
  return {
    record_id: RULE_IDS.retiredHook,
    title: "Don't commit generated files",
    body: "Generated files stay out of git.",
    tags: ["git"],
    status: "retired",
    scope: { type: "project" },
    source: "user",
    proposed_by: { type: "user" },
    enforced_by: [{ kind: "git_hook", reference: "pre-commit" }],
    created_at: RULES_NOW_MS - 30 * DAY,
    updated_at: RULES_NOW_MS - 4 * DAY,
  };
}

export function sampleStale(): StaleRule[] {
  return [
    {
      id: RULE_IDS.staleCart,
      title: "Cart totals are computed on the client",
      reasons: [
        { type: "dead_glob", value: "crates/legacy-cart/**" },
        { type: "dead_check", value: "clippy.toml" },
        { type: "unmatched", weeks: 8 },
      ],
    },
    {
      id: RULE_IDS.staleReqwest,
      title: "Use reqwest with rustls-tls only",
      reasons: [
        { type: "unmatched", weeks: 9 },
        { type: "unconfirmed", weeks: 12 },
      ],
    },
  ];
}

export function sampleHistory(rule: RuleView): RecordVersion[] {
  if (rule.record_id !== RULE_IDS.thiserror) {
    return [
      {
        id: rule.record_id,
        body: rule.body,
        author: rule.proposed_by,
        created_at: rule.created_at,
        status: rule.status,
      },
    ];
  }
  return [
    {
      id: rule.record_id,
      body: rule.body,
      author: { type: "user" },
      created_at: rule.updated_at,
      status: "active",
    },
    {
      id: "50000000-0000-4000-8000-000000000099",
      body: "Use thiserror for errors.",
      author: { type: "user" },
      created_at: RULES_NOW_MS - 24 * DAY,
      status: "superseded",
    },
  ];
}

