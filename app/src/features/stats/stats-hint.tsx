import { Text, View } from "nsh";
import type { ModelHintDto, ProviderInfo } from "../../generated";
import { Banner, Button } from "../../ui";
import { hintBannerCopy } from "./stats-copy";

export type StatsHintBannerProps = {
  readonly hint: ModelHintDto;
  readonly providers: readonly ProviderInfo[];
  readonly busy: boolean;
  readonly onUse: (hint: ModelHintDto) => void;
};

/** One hint: token comparison and Use for <role>. */
export function StatsHintBanner(props: StatsHintBannerProps) {
  return (
    <Banner
      tone="info"
      icon="lightbulb"
      testID={`stats-hint-${props.hint.role}`}
      accessibilityLabel={hintBannerCopy(props.hint, props.providers)}
      actions={
        <Button
          label={`Use for ${props.hint.role}`}
          size="sm"
          testID={`stats-hint-use-${props.hint.role}`}
          disabled={props.busy}
          onPress={() => props.onUse(props.hint)}
        />
      }
    >
      <Text class="text-[13px] leading-[18px] text-foreground">
        {hintBannerCopy(props.hint, props.providers)}
      </Text>
    </Banner>
  );
}

export type StatsHintListProps = {
  readonly hints: readonly ModelHintDto[];
  readonly providers: readonly ProviderInfo[];
  readonly busyRole: string | null;
  readonly onUse: (hint: ModelHintDto) => void;
};

/** Hint banners for the picked project. */
export function StatsHintList(props: StatsHintListProps) {
  return (
    <View class="w-full gap-2">
      <Each of={props.hints} key={(hint: ModelHintDto) => hint.role}>
        {(hint) => (
          <StatsHintBanner
            hint={hint()}
            providers={props.providers}
            busy={props.busyRole === hint().role}
            onUse={props.onUse}
          />
        )}
      </Each>
    </View>
  );
}
