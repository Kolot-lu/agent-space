import type { RuleCheck } from "../../generated";
import { Chip } from "../../ui";
import { enforcedLabel } from "./rules-copy";

export type EnforcedChipProps = {
  readonly checks: readonly RuleCheck[];
};

/** Check name with a check icon, or Advice with a bulb. */
export function EnforcedChip(props: EnforcedChipProps) {
  const advice = props.checks.length === 0;
  return (
    <Chip
      label={enforcedLabel(props.checks)}
      icon={advice ? "lightbulb" : "check-circle"}
      truncate
    />
  );
}
