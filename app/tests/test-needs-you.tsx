import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, PermissionRequest, QuestionDto } from "../src/generated";
import { NeedsYouInbox } from "../src/features/permissions";
import {
  createQuestionDialog,
  createUserQuestions,
  QuestionDialog,
} from "../src/features/questions";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const BACKEND = SAMPLE_AGENTS.find((agent) => agent.name === "backend")!;
const FRONTEND = SAMPLE_AGENTS.find((agent) => agent.name === "frontend")!;

function question(id: string, text: string, at: number, extra: Partial<QuestionDto> = {}): QuestionDto {
  return {
    id,
    project: SAMPLE_WORKSPACE_PROJECT.id,
    task: null,
    asker: BACKEND.id,
    text,
    context: null,
    blocking: true,
    status: "escalated",
    answer: null,
    inbox_message: null,
    escalate_note: null,
    created_at: at,
    updated_at: at,
    answered_at: null,
    escalated_at: at,
    ...extra,
  };
}

const REQUEST: PermissionRequest = {
  id: "perm-1",
  agent_id: BACKEND.id,
  tool_title: "Run cargo test",
  description: "cargo test",
  options: [{ id: "once", label: "Allow once", kind: "allow_once" }],
  status: { type: "pending" },
  created_at: Date.now(),
};

/** "Needs you" over a fake daemon with one request and two questions. */
function Harness() {
  const open = signal<QuestionDto[]>([
    question("q-new", "Which colour?", Date.now() - 5 * 60_000, {
      options: [
        { label: "Blue", recommended: true },
        { label: "Green", recommended: false, description: "Matches the logo" },
      ],
      waiting: [BACKEND.id, FRONTEND.id],
    }),
    question("q-old", "Which regions?", Date.now() - 3 * 3_600_000, {
      options: [
        { label: "Europe", recommended: false },
        { label: "Asia", recommended: false },
      ],
      multiple: true,
    }),
    // As an older daemon sends it: none of the new fields.
    question("q-plain", "Old style?", Date.now() - 60_000),
    question("q-second", "Second of one call?", Date.now() - 30_000, { group: "g", position: 1 }),
    question("q-first", "First of one call?", Date.now() - 30_000, { group: "g", position: 0 }),
    question("q-coordinator", "Not for the user", Date.now(), { status: "open" }),
  ]);
  const sent = signal("");
  const fake = createFakeWorkspaceClient((command: Command) => {
    if (command.type === "list_questions") {
      return { type: "questions", questions: untracked(() => open()) };
    }
    if (command.type === "answer_question") {
      sent.set(`${command.id}|${command.answer}|${(command.chosen ?? []).join("+")}`);
      open.set(untracked(() => open()).filter((row) => row.id !== command.id));
      changed();
      return { type: "question", question: question(command.id, "", 0, { status: "answered" }) };
    }
    if (command.type === "cancel_question") {
      sent.set(`dismissed:${command.id}`);
      open.set(untracked(() => open()).filter((row) => row.id !== command.id));
      changed();
      return { type: "question", question: question(command.id, "", 0, { status: "cancelled" }) };
    }
    return null;
  });
  function changed(): void {
    queueMicrotask(() =>
      fake.client.inject({
        type: "question_changed",
        project: SAMPLE_WORKSPACE_PROJECT.id,
        question: "q-new",
      }),
    );
  }
  /** Mounted once the daemon answers, like the screens of the app. */
  function List() {
    const questions = createUserQuestions({
      client: () => fake.client,
      projectId: () => SAMPLE_WORKSPACE_PROJECT.id,
    });
    const dialog = createQuestionDialog();
    return (
      <>
        <NeedsYouInbox
          requests={[REQUEST]}
          agents={SAMPLE_AGENTS}
          questions={questions()}
          client={fake.client}
          onAnswerQuestion={dialog.open}
        />
        <QuestionDialog
          dialog={dialog}
          client={fake.client}
          questions={questions()}
          agents={SAMPLE_AGENTS}
        />
      </>
    );
  }

  return (
    <View testID="needs-harness" class="flex-1 bg-background p-3">
      <Button
        testID="needs-harness-restore"
        label="Ask the colour again"
        onPress={() => {
          open.set([...open(), question("q-new", "Which colour?", Date.now())]);
          changed();
        }}
      />
      <Button
        testID="needs-harness-add"
        label="Another question"
        onPress={() => {
          open.set([...open(), question("q-added", "One more?", Date.now())]);
          changed();
        }}
      />
      <Text testID="needs-harness-sent">{`sent:${sent()}`}</Text>
      <If when={fake.ready()}>
        <List />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
