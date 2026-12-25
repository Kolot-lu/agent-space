import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { AgentEvent, AgentEventKind } from "../src/generated";
import { ActivityRow, buildTranscriptItems } from "../src/features/workspace";
import { LogView } from "../src/ui";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const LONG_OUTPUT = Array.from({ length: 220 }, (_, i) => `test cart::case_${i} ... ok`).join("\n");
const DIFF_OUTPUT = [
  "-  const submit = () => api.orders.create({ items })",
  "+  const submit = async () => {",
  "+    const order = await api.orders.create({ items, currency })",
  "+    router.push(`/orders/${order.id}`)",
  "+  }",
].join("\n");

const KINDS: AgentEventKind[] = [
  { type: "user_message", text: "Fix the checkout total and run the tests." },
  { type: "assistant_text", text: "I'll read the page first, then edit it and run the tests." },
  { type: "tool_call", call_id: "r1", title: "Read File", tool_kind: "read" },
  { type: "tool_call", call_id: "r1", title: "Read src/routes/checkout/+page.tsx (1 - 80)", tool_kind: "read" },
  { type: "tool_result", call_id: "r1", status: "completed", output: "export default function Checkout() {}" },
  { type: "tool_call", call_id: "e1", title: "Preparing file…", tool_kind: "edit" },
  { type: "tool_call", call_id: "e1", title: "Edit src/routes/checkout/+page.tsx", tool_kind: "edit", added: 4, removed: 1 },
  { type: "tool_result", call_id: "e1", status: "completed", output: DIFF_OUTPUT },
  { type: "tool_call", call_id: "x1", title: "Terminal", tool_kind: "execute" },
  { type: "tool_call", call_id: "x1", title: "cargo test -p orders", tool_kind: "execute", description: "Run the cart unit tests" },
  { type: "tool_result", call_id: "x1", status: "completed", output: LONG_OUTPUT },
  { type: "tool_call", call_id: "x2", title: "ls -la dist", tool_kind: "execute", description: "Check the build folder" },
  { type: "tool_result", call_id: "x2", status: "failed", output: "ls: dist: No such file or directory" },
  { type: "tool_call", call_id: "k1", title: "kas: set_role_model", tool_kind: "other" },
  { type: "tool_result", call_id: "k1", status: "completed", output: "ok" },
  { type: "tool_call", call_id: "k2", title: "kas: list_models", tool_kind: "other" },
  {
    type: "assistant_text",
    text: "Done: the total now shows VAT as its own line.\n\n- uses `currency` from the cart\n- adds a **VAT** row\n\n```ts\nconst vat = total * 0.2;\n```",
  },
];

const EVENTS: AgentEvent[] = KINDS.map((kind, i) => ({
  agent_id: AGENT,
  seq: i + 1,
  at: i + 1,
  kind,
}));

/** Agent chat fixture: one card per action — Read, Edit, Run (long output), kas tools. */
function Harness() {
  const expanded = signal<ReadonlySet<string>>(new Set(["6"]));
  const rows = buildTranscriptItems(EVENTS);
  return (
    <View testID="action-cards-root" class="flex-1 bg-background p-4">
      <LogView
        testID="action-cards-log"
        class="flex-1 min-h-0"
        lines={rows}
        estimatedItemSize={48}
        followEnd={false}
        selectable
        tone="page"
      >
        {(item) => (
          <ActivityRow
            item={item as () => (typeof rows)[number]}
            isOutputExpanded={(id) => expanded().has(id)}
            onToggleOutput={(id) => {
              const next = new Set(expanded());
              if (!next.delete(id)) {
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
    <View style={{ width: 720, height: 760 }}>
      <Harness />
    </View>
  </Window>
));
