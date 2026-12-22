import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { Button } from "../../ui";
import { createToolingFake } from "../tooling/tooling-fake";
import { ReviewMergeQueue } from "./review-merge-queue";
import type { Command, MergeEntryDto } from "../../generated";

const PROJECT = "11111111-1111-4111-8111-111111111001";
const TASK = "11111111-1111-4111-8111-111111111101";

function entry(step: MergeEntryDto["step"]): MergeEntryDto {
  return {
    id: "11111111-1111-4111-8111-111111111201",
    project: PROJECT,
    task: TASK,
    repo: "11111111-1111-4111-8111-111111111301",
    repo_name: "app",
    branch: "kas/p/w",
    target: "main",
    step,
    attempts: 0,
    queued_at: 1,
    updated_at: 1,
  };
}

const FIRST: MergeEntryDto = {
  ...entry({ type: "queued" }),
  id: "11111111-1111-4111-8111-111111111200",
  task: "11111111-1111-4111-8111-111111111199",
  queued_at: 0,
};

type Mode = "queued" | "checking" | "sent_back" | "blocked";

function Harness() {
  const mode = signal<Mode>("queued");
  const fake = createToolingFake("merge-queue-harness", (command: Command) =>
    answer(command, mode()),
  );
  return (
    <View class="flex-1 bg-background p-4 gap-3">
      <Text testID="merge-queue-harness-log" class="text-[11px] text-fg-3">
        {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
      </Text>
      <View class="flex-row gap-2">
        <Button
          testID="merge-queue-mode-queued"
          label="queued"
          size="sm"
          onPress={() => mode.set("queued")}
        />
        <Button
          testID="merge-queue-mode-checking"
          label="checking"
          size="sm"
          onPress={() => mode.set("checking")}
        />
        <Button
          testID="merge-queue-mode-sent"
          label="sent"
          size="sm"
          onPress={() => mode.set("sent_back")}
        />
        <Button
          testID="merge-queue-mode-blocked"
          label="blocked"
          size="sm"
          onPress={() => mode.set("blocked")}
        />
      </View>
      <If when={fake.ready() && mode() === "queued"}>
        <ReviewMergeQueue client={fake.client} project={PROJECT} task={TASK} />
      </If>
      <If when={fake.ready() && mode() === "checking"}>
        <ReviewMergeQueue client={fake.client} project={PROJECT} task={TASK} />
      </If>
      <If when={fake.ready() && mode() === "sent_back"}>
        <ReviewMergeQueue client={fake.client} project={PROJECT} task={TASK} />
      </If>
      <If when={fake.ready() && mode() === "blocked"}>
        <ReviewMergeQueue client={fake.client} project={PROJECT} task={TASK} />
      </If>
    </View>
  );
}

function answer(command: Command, mode: Mode) {
  if (command.type === "get_merge_queue") {
    return { type: "merge_queue" as const, entries: entriesFor(mode) };
  }
  if (command.type === "retry_merge") {
    return { type: "merge_entry" as const, entry: entry({ type: "queued" }) };
  }
  return { type: "done" as const };
}

function entriesFor(mode: Mode): MergeEntryDto[] {
  if (mode === "queued") {
    return [FIRST, entry({ type: "queued" })];
  }
  if (mode === "checking") {
    return [entry({ type: "checking", done: 2, total: 3 })];
  }
  if (mode === "sent_back") {
    return [
      entry({
        type: "sent_back",
        reason: { type: "check_failed", check: "fmt", run: "c1" },
      }),
    ];
  }
  return [entry({ type: "blocked", reason: { type: "target_moving" } })];
}

mount(() => (
  <Window id="review-merge-queue-harness">
    <Harness />
  </Window>
));
