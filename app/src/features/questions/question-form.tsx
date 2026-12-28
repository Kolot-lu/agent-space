import { Text, View } from "nsh";
import { RadioGroup } from "nsh/base";
import type { QuestionDto, QuestionOptionDto } from "../../generated";
import { Button, Checkbox, TextInput } from "../../ui";
import { AssistantReply } from "../workspace/assistant-reply";
import type { QuestionDraft } from "./question-draft";
import { QuestionOptionRow } from "./question-option-row";

export type QuestionFormProps = {
  readonly question: QuestionDto;
  readonly draft: QuestionDraft;
  /** Position in the dialog, for test ids. */
  readonly index: number;
  /** "Question 2 of 3", empty for a single question. */
  readonly heading: string;
  /** What became of it, or what it still needs; empty when there is nothing to say. */
  readonly state: string;
  /** False once it is answered or closed: the form gives way to the state. */
  readonly open: boolean;
  readonly disabled: boolean;
};

/** One question in the answer dialog, in full: nothing here is cut. */
export function QuestionForm(props: QuestionFormProps) {
  const draft = () => props.draft;
  const options = () => props.question.options ?? [];
  const multiple = () => props.question.multiple === true;
  const context = () => props.question.context?.trim() ?? "";
  const note = () => props.question.escalate_note?.trim() ?? "";

  function toggle(index: number): void {
    const chosen = draft().chosen();
    if (!multiple()) {
      draft().chosen.set([index]);
    } else if (chosen.includes(index)) {
      draft().chosen.set(chosen.filter((item) => item !== index));
    } else {
      draft().chosen.set([...chosen, index].sort((a, b) => a - b));
    }
  }

  const rows = () => (
    <Each of={options()} key={(option: QuestionOptionDto) => option.label}>
      {(option, index) => (
        <QuestionOptionRow
          testID={`question-option-${props.index}-${index()}`}
          option={option()}
          multiple={multiple()}
          checked={draft().chosen().includes(index())}
          disabled={props.disabled}
          onToggle={() => toggle(index())}
        />
      )}
    </Each>
  );

  return (
    <View testID={`question-form-${props.index}`} class="w-full min-w-0 gap-2">
      <If when={props.heading !== "" || props.state !== ""}>
        <View class="flex-row items-center gap-2">
          <Text class="flex-1 min-w-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
            {props.heading}
          </Text>
          <Text
            testID={`question-state-${props.index}`}
            class="text-[11px] text-muted-foreground"
          >
            {props.state}
          </Text>
        </View>
      </If>
      <Text class="text-[14px] leading-[20px] font-semibold text-foreground">
        {props.question.text}
      </Text>
      <If when={context() !== ""}>
        <AssistantReply
          testID={`question-context-${props.index}`}
          markdown={context}
          streaming={() => false}
        />
      </If>
      <If when={note() !== ""}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">{note()}</Text>
      </If>
      <If when={props.open}>
        <If when={options().length > 0}>
          <If
            when={multiple()}
            else={
              <RadioGroup accessibilityLabel={props.question.text} axis="vertical" class="gap-1.5">
                {rows()}
              </RadioGroup>
            }
          >
            <View class="gap-1.5">{rows()}</View>
          </If>
          <If when={!multiple() && draft().chosen().length > 0}>
            <Button
              testID={`question-clear-choice-${props.index}`}
              label="Clear choice"
              size="sm"
              variant="ghost"
              class="self-start"
              disabled={props.disabled}
              onPress={() => draft().chosen.set([])}
            />
          </If>
        </If>
        <TextInput
          testID={`question-answer-input-${props.index}`}
          value={draft().text()}
          multiline
          placeholder={options().length > 0 ? "Or write your own answer…" : "Your answer…"}
          accessibilityLabel="Your answer"
          disabled={props.disabled}
          onChange={(value) => draft().text.set(value)}
          class="w-full min-h-[64px]"
        />
        <Checkbox
          testID={`question-save-as-rule-${props.index}`}
          checked={draft().saveAsRule()}
          disabled={props.disabled}
          accessibilityLabel="Save as rule"
          onChange={(checked) => draft().saveAsRule.set(checked)}
        >
          <Text class="text-[12px] leading-[16px] text-foreground">Save as rule</Text>
        </Checkbox>
      </If>
    </View>
  );
}
