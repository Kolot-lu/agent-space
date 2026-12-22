import { expect, test } from "nsh/test";
import { wait } from "../../api/fake-client";
import type { AgentEvent, Command, CommandOutput } from "../../generated";
import { createFakeDevice } from "./fake-device";
import { permission, project, question } from "./fixtures";
import { resyncDevice } from "./resync";
import { createSeqTracker } from "./seq-tracker";

const event = (seq: number): AgentEvent =>
  ({ agent_id: "agent-1", seq, at: seq, kind: { type: "turn_finished" } }) as unknown as AgentEvent;

function answerWith(history: AgentEvent[]): (command: Command) => CommandOutput {
  return (command) => {
    switch (command.type) {
      case "list_projects":
        return { type: "projects", projects: [project("p1", "shop-api", "/srv/shop")] };
      case "list_pending_permissions":
        return { type: "permissions", requests: [permission("perm-1", "agent-1", "Run tests", 20)] };
      case "list_questions":
        return { type: "questions", questions: [question("q-1", "p1", "Which region?", 10)] };
      case "tail_events":
        return {
          type: "agent_events",
          events: history.filter((e) => e.seq > command.after_seq),
        };
      default:
        return { type: "done" };
    }
  };
}

test("resync tails every known agent after its last seq and reloads needs-you first", async () => {
  const tracker = createSeqTracker();
  const device = createFakeDevice({
    device: "dev-vps",
    answer: answerWith([event(1), event(2), event(3), event(4)]),
    onOutcome: tracker.observeOutcome,
  });
  device.client.start();
  await wait(20);
  device.welcome();
  await wait(20);
  tracker.observeEvent({ type: "agent_event_appended", event: event(2) });
  const injected: number[] = [];
  device.client.subscribe((e) => {
    if (e.type === "agent_event_appended") {
      injected.push(e.event.seq);
    }
  });

  const result = await resyncDevice(device.client, { id: "dev-vps", name: "vps-hetzner" }, tracker);

  expect(result.events).toBe(2);
  expect(injected).toEqual([3, 4]);
  expect(result.needsYou.map((i) => i.kind)).toEqual(["permission", "question"]);
  const types = device.sent().map((c) => c.type);
  expect(types.indexOf("list_pending_permissions")).toBeLessThan(types.indexOf("tail_events"));
  const first = device.sent().find((c) => c.type === "tail_events") as Extract<Command, { type: "tail_events" }>;
  expect(first.after_seq).toBe(2);
  expect(tracker.lastSeen("agent-1")).toBe(4);
  device.client.dispose();
});
