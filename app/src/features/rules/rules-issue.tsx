import { View } from "nsh";
import type { RuleIssue } from "../../generated";
import { Button, Chip } from "../../ui";

/** CheckRule / import hygiene line, shared by the Add sheet and import rows. */
export function ruleIssueLabel(issue: RuleIssue): string {
  if (issue.kind === "conflict") {
    return `Possible conflict with “${issue.other_title}”`;
  }
  return `Possible duplicate of “${issue.other_title}”`;
}

export type RuleIssueLineProps = {
  readonly issue: RuleIssue;
  readonly onOpen: () => void;
};

/**
 * Warning chip plus a link that opens the other rule.
 */
export function RuleIssueLine(props: RuleIssueLineProps) {
  return (
    <View class="gap-1">
      <RuleIssueChip issue={props.issue} wrap />
      <Button
        label={`Open “${props.issue.other_title}”`}
        size="sm"
        variant="link"
        testID={`rules-issue-${props.issue.other}`}
        onPress={props.onOpen}
      />
    </View>
  );
}

export type RuleIssueChipProps = {
  readonly issue: RuleIssue;
  readonly wrap?: boolean;
};

/** Compact warning chip for a duplicate or conflict. */
export function RuleIssueChip(props: RuleIssueChipProps) {
  const wrap = props.wrap === true;
  return (
    <Chip
      label={ruleIssueLabel(props.issue)}
      tone="warning"
      wrap={wrap}
      truncate={!wrap}
      tooltip={ruleIssueLabel(props.issue)}
    />
  );
}
