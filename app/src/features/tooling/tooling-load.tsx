import type { JSX } from "nsh";
import { View } from "nsh";
import { EmptyState, LoadingIndicator } from "../../ui";

export type ToolingLoadProps = {
  readonly loading: () => boolean;
  readonly error: () => string | null;
  readonly loadingLabel: string;
  readonly errorTitle: string;
  readonly children?: JSX.Element;
};

/** Loading, load error, or the ready body of a tooling settings screen. */
export function ToolingLoad(props: ToolingLoadProps) {
  return (
    <View>
      <If when={props.loading()}>
        <LoadingIndicator label={props.loadingLabel} />
      </If>
      <If when={props.error()}>
        {(message) => (
          <EmptyState title={props.errorTitle} description={message()} />
        )}
      </If>
      <If when={!props.loading() && props.error() == null}>
        {props.children}
      </If>
    </View>
  );
}
