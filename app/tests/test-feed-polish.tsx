import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { AgentEvent, PermissionRequest } from "../src/generated";
import {
  ActivityRow,
  buildTranscriptItems,
  visibleTranscriptItems,
} from "../src/features/workspace";
import { LogView } from "../src/ui";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const LONG_OUTPUT = Array.from(
  { length: 12 },
  (_, i) =>
    i === 0
      ? "total 48\ndrwxr-xr-x  12 demo  staff   384 Dec 15 14:20 ."
      : `-rw-r--r--   1 demo  staff  ${1000 + i} Dec 15 14:1${i} src/file-${i}.rs`,
).join("\n");

const EVENTS: AgentEvent[] = [
  { agent_id: AGENT, seq: 1, at: 1, kind: { type: "started" } },
  {
    agent_id: AGENT,
    seq: 2,
    at: 2,
    kind: {
      type: "user_message",
      text: "Please fix the checkout total:\nshow VAT as a separate line.",
    },
  },
  {
    agent_id: AGENT,
    seq: 3,
    at: 3,
    kind: {
      type: "assistant_text",
      text: "Got it. I'll inspect the checkout module and add a VAT line under the total.",
    },
  },
  {
    agent_id: AGENT,
    seq: 4,
    at: 4,
    kind: {
      type: "tool_call",
      call_id: "c-ls",
      title: "ls -la src",
      tool_kind: "execute",
    },
  },
  {
    agent_id: AGENT,
    seq: 5,
    at: 5,
    kind: {
      type: "tool_result",
      call_id: "c-ls",
      status: "completed",
      output: LONG_OUTPUT,
    },
  },
  {
    agent_id: AGENT,
    seq: 6,
    at: 6,
    kind: {
      type: "tool_call",
      call_id: "c-rm",
      title: "rm -rf dist",
      tool_kind: "execute",
    },
  },
  {
    agent_id: AGENT,
    seq: 7,
    at: 7,
    kind: { type: "permission_requested", request_id: "perm-wait" },
  },
];

const PENDING: PermissionRequest[] = [
  {
    id: "perm-wait",
    agent_id: AGENT,
    tool_title: "rm -rf dist",
    description: "Delete the dist folder",
    options: [{ id: "allow", label: "Allow once", kind: "allow_once" }],
    status: { type: "pending" },
    created_at: 7,
  },
];

/**
 * Feed polish fixture: user bubble, assistant reply, collapsed long tool
 * output, pending permission row (no raw id).
 */
function Harness() {
  const expanded = signal<ReadonlySet<string>>(new Set());
  const rows = () =>
    visibleTranscriptItems(buildTranscriptItems(EVENTS), PENDING);

  return (
    <View testID="feed-polish-root" class="flex-1 bg-background p-4">
      <LogView
        testID="feed-polish-log"
        class="flex-1 min-h-0"
        lines={rows()}
        estimatedItemSize={48}
        followEnd={false}
        selectable
      >
        {(item) => (
          <ActivityRow
            item={item as () => ReturnType<typeof rows>[number]}
            isOutputExpanded={(id) => expanded().has(id)}
            onToggleOutput={(id) => {
              const next = new Set(expanded());
              if (next.has(id)) {
                next.delete(id);
              } else {
                next.add(id);
              }
              expanded.set(next);
            }}
          />
        )}
      </LogView>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <View style={{ width: 720, height: 900 }}>
      <Harness />
    </View>
  </Window>
));
