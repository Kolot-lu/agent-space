import { Text, View } from "nsh";
import { Chip, Panel, StatusPill } from "../../../ui";
import type { IntegrationsController } from "./integrations-controller";
import { prRows, type PrRow } from "./integrations-model";

/** "Recent pull requests": newest first, live through forge_changed. */
export function IntegrationsPrs(props: {
  readonly controller: IntegrationsController;
}) {
  const rows = () => {
    const view = props.controller.view();
    return view == null ? [] : prRows(view, props.controller.tasks());
  };
  return (
    <View class="gap-1.5" testID="integrations-prs">
      <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Recent pull requests
      </Text>
      <Panel class="overflow-hidden">
        <If when={rows().length === 0}>
          <Text testID="integrations-prs-empty" class="px-3 py-3 text-[13px] text-muted-foreground">
            No pull requests yet. Approve a task to open one.
          </Text>
        </If>
        <Each of={rows()} key={(row: PrRow) => row.id}>
          {(row) => (
            <View
              testID={`integrations-pr-${row().number}`}
              class="flex-row items-center gap-2.5 px-3 py-2 border-b border-border"
            >
              <Text class="text-[13px] font-mono text-accent">{`#${row().number}`}</Text>
              <Text class="flex-1 text-[13px] text-foreground">{row().title}</Text>
              <If when={row().repoName !== ""}>
                <Chip label={row().repoName} icon="branch" />
              </If>
              <StatusPill
                testID={`integrations-pr-status-${row().number}`}
                kind={row().status}
                label={row().statusText}
              />
            </View>
          )}
        </Each>
      </Panel>
    </View>
  );
}
