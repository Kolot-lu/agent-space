import { expect, test } from "nsh/test";
import type { Message } from "../../generated";
import { countUnreadForAgent, unreadCountsByAgent } from "./unread";

const AGENT_A = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const AGENT_B = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
const PROJECT = "11111111-1111-4111-8111-111111111111";

function msg(
  id: string,
  to: Message["to"],
  readAt?: number,
): Message {
  return {
    id,
    project_id: PROJECT,
    from: { type: "user" },
    to,
    kind: "note",
    subject: "s",
    body: "b",
    created_at: 1,
    ...(readAt != null ? { read_at: readAt } : {}),
  };
}

test("counts unread only for the recipient agent", () => {
  const messages = [
    msg("1", { type: "agent", id: AGENT_A }),
    msg("2", { type: "agent", id: AGENT_A }, 10),
    msg("3", { type: "agent", id: AGENT_B }),
    msg("4", { type: "broadcast" }),
  ];
  expect(countUnreadForAgent(messages, AGENT_A)).toBe(1);
  expect(countUnreadForAgent(messages, AGENT_B)).toBe(1);
  const map = unreadCountsByAgent(messages);
  expect(map.get(AGENT_A)).toBe(1);
  expect(map.get(AGENT_B)).toBe(1);
});
