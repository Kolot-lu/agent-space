import { Text, View } from "nsh";
import type { ReviewFindingDto, TaskReviewRecordDto } from "../../generated";
import { Chip } from "../../ui";
import {
  findingPlace,
  reviewStateLine,
  severityLabel,
  verdictLabel,
} from "./reviewer-copy";

export type ReviewRecordProps = {
  readonly record: () => TaskReviewRecordDto;
  readonly earlier?: boolean;
  readonly hideState?: boolean;
};

/**
 * One review: state line or verdict chip, summary and findings.
 */
export function ReviewRecord(props: ReviewRecordProps) {
  const record = () => props.record();
  const line = () => reviewStateLine(record().state);
  const cancelled = () => record().state.kind === "cancelled";
  const testID = () =>
    props.earlier === true
      ? `reviewer-earlier-${record().id}`
      : "reviewer-latest";
  return (
    <View testID={testID()} class="gap-2">
      <If when={props.hideState !== true && line() != null}>
        <Text
          testID="reviewer-state"
          class={
            cancelled()
              ? "text-[13px] text-muted-foreground"
              : "text-[13px] text-foreground"
          }
        >
          {line()}
        </Text>
      </If>
      <If when={record().state.kind === "done"}>
        <VerdictChip record={record} />
      </If>
      <If when={record().summary != null && record().summary !== ""}>
        <Text class="text-[13px] leading-[18px] text-foreground">
          {record().summary}
        </Text>
      </If>
      <Each of={record().findings} key={(_, index) => index}>
        {(finding, index) => (
          <FindingRow finding={finding} index={index()} />
        )}
      </Each>
    </View>
  );
}

function VerdictChip(props: { readonly record: () => TaskReviewRecordDto }) {
  const verdict = () => {
    const state = props.record().state;
    return state.kind === "done" ? state.verdict : "approve";
  };
  return (
    <Chip
      testID="reviewer-verdict"
      label={verdictLabel(verdict())}
      tone={verdict() === "request_changes" ? "warning" : "default"}
    />
  );
}

function FindingRow(props: {
  readonly finding: () => ReviewFindingDto;
  readonly index: number;
}) {
  const finding = () => props.finding();
  const place = () => findingPlace(finding().file, finding().line);
  const tone = () =>
    finding().severity === "blocker" || finding().severity === "major"
      ? "warning"
      : "default";
  return (
    <View testID={`reviewer-finding-${props.index}`} class="gap-1">
      <View class="flex-row items-center gap-2 flex-wrap">
        <Chip
          testID={`reviewer-severity-${props.index}`}
          label={severityLabel(finding().severity)}
          tone={tone()}
        />
        <If when={place() != null}>
          <Text class="font-mono text-[12px] text-muted-foreground">{place()}</Text>
        </If>
      </View>
      <Text class="text-[13px] leading-[18px] text-foreground">{finding().text}</Text>
    </View>
  );
}
