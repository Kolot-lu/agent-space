import { expect, test } from "nsh/test";
import type { Agent, Message } from "../../generated";
import { MESSAGE_KINDS, messageKindLabel } from "./message-kind";
import {
  countUnreadMessages,
  filterMessagesByAgent,
  recipientLabel,
  senderLabel,
  upsertMessage,
} from "./upsert-message";

const PROJECT = "11111111-1111-4111-8111-111111111111";
const AGENT_A = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const AGENT_B = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";

const AGENTS: readonly Agent[] = [
  {
    id: AGENT_A,
    project_id: PROJECT,
    name: "backend",
    role: "backend",
    kind: "worker",
    model: { provider: "claude", model: "sonnet" },
    permission_mode: "manual",
    status: { type: "idle" },
    token_usage: { input: 0, output: 0, cache_read: 0, cache_write: 0 },
  },
];

function msg(id: string, overrides: Partial<Message> = {}): Message {
  return {
    id,
    project_id: PROJECT,
    from: { type: "agent", id: AGENT_A },
    to: { type: "agent", id: AGENT_B },
    kind: "note",
    subject: "s",
    body: "b",
    created_at: 1,
    ...overrides,
  };
}

test("upsertMessage prepends new and replaces existing", () => {
  const first = msg("1");
  const second = msg("2");
  const withTwo = upsertMessage([first], second);
  expect(withTwo.map((m) => m.id)).toEqual(["2", "1"]);
  const updated = upsertMessage(withTwo, {
    ...first,
    subject: "updated",
  });
  expect(updated).toHaveLength(2);
  expect(updated.find((m) => m.id === "1")?.subject).toBe("updated");
  expect(updated[0].id).toBe("2");
});

test("messageKindLabel covers every MessageKind", () => {
  for (const kind of MESSAGE_KINDS) {
    expect(messageKindLabel(kind).length).toBeGreaterThan(0);
  }
  expect(messageKindLabel("question")).toBe("Question");
  expect(messageKindLabel("contract_changed")).toBe("Contract changed");
});

test("filterMessagesByAgent keeps involved messages", () => {
  const messages = [
    msg("1", {
      from: { type: "agent", id: AGENT_A },
      to: { type: "broadcast" },
    }),
    msg("2", { from: { type: "user" }, to: { type: "agent", id: AGENT_B } }),
    msg("3", {
      from: { type: "agent", id: AGENT_B },
      to: { type: "agent", id: AGENT_B },
    }),
  ];
  expect(filterMessagesByAgent(messages, null).map((m) => m.id)).toEqual([
    "1",
    "2",
    "3",
  ]);
  expect(filterMessagesByAgent(messages, AGENT_A).map((m) => m.id)).toEqual([
    "1",
  ]);
  expect(filterMessagesByAgent(messages, AGENT_B).map((m) => m.id)).toEqual([
    "2",
    "3",
  ]);
});

test("countUnreadMessages uses read_at", () => {
  expect(
    countUnreadMessages([msg("1"), msg("2", { read_at: 10 }), msg("3")]),
  ).toBe(2);
});

test("party labels for user broadcast and agent", () => {
  expect(senderLabel({ type: "user" }, AGENTS)).toBe("You");
  expect(senderLabel({ type: "agent", id: AGENT_A }, AGENTS)).toBe("backend");
  expect(recipientLabel({ type: "broadcast" }, AGENTS)).toBe("All");
  expect(recipientLabel({ type: "agent", id: AGENT_A }, AGENTS)).toBe(
    "backend",
  );
});
