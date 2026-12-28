import { Text, View } from "nsh";
import { Checkbox, Radio } from "nsh/base";
import type { QuestionOptionDto } from "../../generated";
import { Chip } from "../../ui";

export type QuestionOptionRowProps = {
  readonly option: QuestionOptionDto;
  readonly multiple: boolean;
  readonly checked: boolean;
  readonly disabled: boolean;
  readonly testID: string;
  readonly onToggle: () => void;
};

const ROW = [
  "group w-full flex-row items-start gap-2.5 rounded-(--radius-panel) border px-3 py-2",
  "focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring",
  "disabled:opacity-50",
].join(" ");

function rowClass(checked: boolean): string {
  return `${ROW} ${
    checked
      ? "border-accent bg-accent-soft hover:bg-accent-soft"
      : "border-border bg-card hover:bg-surface-2"
  }`;
}

function OptionText(props: { readonly option: QuestionOptionDto }) {
  return (
    <View class="flex-1 min-w-0 gap-0.5">
      <Text class="text-[13px] leading-[18px] text-foreground">{props.option.label}</Text>
      <If when={props.option.recommended}>
        <Chip label="Recommended" />
      </If>
      <If when={(props.option.description ?? "") !== ""}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {props.option.description ?? ""}
        </Text>
      </If>
    </View>
  );
}

/** One proposed answer on a full-width row: a radio, or a checkbox when several fit. */
export function QuestionOptionRow(props: QuestionOptionRowProps) {
  return (
    <If
      when={props.multiple}
      else={
        <Radio
          testID={props.testID}
          checked={props.checked}
          disabled={props.disabled}
          onChange={() => props.onToggle()}
          class={rowClass(props.checked)}
        >
          <View
            class={`mt-0.5 size-3.5 flex-none items-center justify-center rounded-full border-[1.5px] ${
              props.checked ? "border-accent" : "border-border"
            }`}
          >
            <View class={`size-1.5 rounded-full ${props.checked ? "bg-accent" : "bg-transparent"}`} />
          </View>
          <OptionText option={props.option} />
        </Radio>
      }
    >
      <Checkbox
        testID={props.testID}
        checked={props.checked}
        disabled={props.disabled}
        onChange={() => props.onToggle()}
        class={rowClass(props.checked)}
        indicatorClass="mt-0.5 size-4 flex-none items-center justify-center rounded-[4px] border border-border bg-card checked:border-primary checked:bg-primary"
        indicator={
          <Text class="text-[10px] leading-[10px] font-bold text-primary-foreground">
            {props.checked ? "✓" : ""}
          </Text>
        }
      >
        <OptionText option={props.option} />
      </Checkbox>
    </If>
  );
}
