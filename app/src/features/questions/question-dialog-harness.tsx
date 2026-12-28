import { Text, View, keymap, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { CommandOutput, QuestionDto } from "../../generated";
import { NeedsYouInbox } from "../permissions/needs-you-inbox";
import { QuestionDialog } from "./question-dialog";
import { createQuestionDialog } from "./question-dialog-state";
import { createQuestionFakeClient } from "./question-fake-client";
import { dialogQuestions, type DialogCase } from "./question-dialog-fixtures";

/**
 * "Needs you" column and the answer dialog against a fake daemon.
 * Mod+Shift+K answers every question "elsewhere", as another window would;
 * Mod+Shift+D loses the connection.
 */
export function mountDialogHarness(which: DialogCase, fail = false): void {
  function Harness() {
    const open = signal<readonly QuestionDto[]>(dialogQuestions(which));
    const log = signal<readonly string[]>([]);
    const dialog = createQuestionDialog();
    const fake = createQuestionFakeClient((command) => {
      if (command.type !== "answer_question" && command.type !== "cancel_question") {
        return { ok: { type: "done" } };
      }
      if (fail) {
        return { fail: "answer failed" };
      }
      const question = open().find((item) => item.id === command.id)!;
      log.set([
        ...log(),
        command.type === "cancel_question"
          ? `cancel:${question.position ?? 0}`
          : `answer:${question.position ?? 0}|${command.answer}|${(command.chosen ?? []).join(",")}|${command.save_as ?? ""}`,
      ]);
      open.set(open().filter((item) => item.id !== command.id));
      return { ok: { type: "question", question } satisfies CommandOutput };
    });
    keymap.bind("mod+shift+k", () => open.set([]), { when: "always" });
    keymap.bind("mod+shift+d", () => fake.client.stop(), { when: "always" });
    return (
      <View class="flex-1 flex-row bg-background">
        <View class="flex-1 p-4 gap-1">
          <Each of={log()} key={(line: string) => line}>
            {(line) => <Text class="text-[12px] text-foreground">{line()}</Text>}
          </Each>
        </View>
        <View testID="dialog-harness-column" class="w-[300px] bg-surface p-4">
          <If when={fake.ready()}>
            <NeedsYouInbox
              requests={[]}
              agents={[]}
              client={fake.client}
              questions={open()}
              onAnswerQuestion={dialog.open}
            />
            <QuestionDialog
              dialog={dialog}
              client={fake.client}
              questions={open()}
              agents={[]}
            />
          </If>
        </View>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
