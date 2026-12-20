import { Text, View } from "nsh";
import { Button as NshButton, Tooltip } from "nsh/base";
import type { RuleImportCandidate } from "../../generated";
import { Checkbox, Chip } from "../../ui";
import { RuleIssueChip } from "./rules-issue";
import { candidateKey } from "./rules-import-copy";
import { scopeIcon, scopeLabel, type PlanNodeName } from "./rules-copy";

export type RulesImportRowProps = {
  readonly path: string;
  readonly candidate: RuleImportCandidate;
  readonly index: number;
  readonly checked: boolean;
  readonly expanded: boolean;
  readonly nodes: readonly PlanNodeName[];
  readonly onToggle: () => void;
  readonly onExpand: () => void;
};

/**
 * One import candidate: checkbox, title, issues, scope and tag.
 */
export function RulesImportRow(props: RulesImportRowProps) {
  const key = () => candidateKey(props.path, props.candidate, props.index);
  const bodyDiffers = () => props.candidate.body !== props.candidate.title;
  return (
    <View
      testID={`rules-import-row-${key()}`}
      class={[
        "gap-1 px-3 py-2 border-b border-border",
        props.checked ? "bg-card" : "bg-surface-2",
      ].join(" ")}
    >
      <View class="flex-row items-center gap-2.5">
        <Checkbox
          checked={props.checked}
          testID={`rules-import-check-${key()}`}
          accessibilityLabel={props.candidate.title}
          onChange={() => props.onToggle()}
        />
        <NshButton
          testID={`rules-import-title-${key()}`}
          accessibilityLabel={props.candidate.title}
          onPress={() => props.onExpand()}
          tooltip={
            bodyDiffers() ? (
              <Tooltip
                placement="bottom"
                class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm max-w-[280px]"
              >
                <Text class="text-[12px] text-popover-foreground">
                  {props.candidate.body}
                </Text>
              </Tooltip>
            ) : undefined
          }
          class="flex-1 min-w-0 items-start"
        >
          <Text
            class={[
              "text-[13px] leading-[17px]",
              props.checked ? "text-foreground" : "text-muted-foreground",
            ].join(" ")}
          >
            {props.candidate.title}
          </Text>
        </NshButton>
        <Text class="text-[11px] leading-[14px] text-fg-3 tabular-nums flex-none">
          {`Line ${props.candidate.line}`}
        </Text>
        <Chip
          label={scopeLabel(props.candidate.scope, props.nodes)}
          icon={scopeIcon(props.candidate.scope)}
          truncate
        />
        <Each of={props.candidate.tags}>
          {(tag) => <Chip label={tag()} />}
        </Each>
      </View>
      <If when={props.candidate.issues.length > 0}>
        <View class="pl-7 gap-1">
          <Each of={[...props.candidate.issues]}>
            {(issue) => <RuleIssueChip issue={issue()} wrap />}
          </Each>
        </View>
      </If>
      <If when={props.expanded && bodyDiffers()}>
        <Text class="pl-7 text-[12px] leading-[16px] text-muted-foreground">
          {props.candidate.body}
        </Text>
      </If>
    </View>
  );
}
