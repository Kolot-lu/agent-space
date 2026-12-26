import { Scroll, Text, View } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { Button, LoadingIndicator, loadWhen } from "../../ui";
import { createUsageController } from "./usage-controller";
import { USAGE_SUBTITLE, USAGE_TITLE } from "./usage-copy";
import { UsageBudgets } from "./usage-budgets";
import { UsageDaily } from "./usage-daily";
import { UsageDeleteDialog } from "./usage-delete-dialog";
import { UsageEditor } from "./usage-editor";
import { UsageProviders } from "./usage-providers";
import { UsageTable } from "./usage-table";
import { UsageTotals } from "./usage-totals";

export type UsageSettingsProps = {
  readonly client: DaemonClient;
  readonly projects?: readonly Project[] | null;
  readonly nowMs?: number;
  /** Hides providers that are not set up. Omitted: show all. */
  readonly isReady?: (provider: string) => boolean;
};

/** Settings › Usage & limits. */
export function UsageSettings(props: UsageSettingsProps) {
  const controller = createUsageController(() => props.client);

  loadWhen(
    () => props.client,
    () => controller.reload(),
  );

  const summary = () => controller.session.summary();

  return (
    <View testID="usage-settings" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-5">
        <View class="w-full max-w-[1040px] gap-4">
          <View class="flex-row items-start gap-2.5 flex-wrap">
            <View class="flex-1 min-w-[260px] gap-1">
              <Text
                testID="usage-title"
                class="text-[20px] leading-[26px] font-semibold text-foreground"
              >
                {USAGE_TITLE}
              </Text>
              <Text class="text-[13px] leading-[18px] text-muted-foreground">
                {USAGE_SUBTITLE}
              </Text>
            </View>
            <Button
              label="Refresh"
              icon="refresh"
              testID="usage-refresh"
              onPress={() => {
                void controller.reload();
              }}
            />
          </View>
          <If when={controller.loading() && summary() == null}>
            <LoadingIndicator testID="usage-loading" label="Loading usage…" />
          </If>
          <If when={controller.session.error()}>
            {(message) => (
              <Text testID="usage-error" class="text-[13px] text-destructive">
                {message()}
              </Text>
            )}
          </If>
          <UsageProviders
            usage={controller.accountUsage()}
            providers={controller.providers()}
            nowMs={props.nowMs}
            isReady={props.isReady}
          />
          <If when={summary()}>
            {(value) => (
              <UsageTotals
                today={value().today}
                thisWeek={value().this_week}
              />
            )}
          </If>
          <UsageBudgets
            statuses={controller.session.budgets()}
            projects={
              controller.projects().length > 0
                ? controller.projects()
                : (props.projects ?? [])
            }
            tasks={controller.tasks()}
            onAdd={() => controller.openCreate()}
            onEdit={(status) => controller.openEdit(status)}
            onDelete={(id) => controller.deleteId.set(id)}
          />
          <View class="flex-row gap-3 items-start flex-wrap">
            <View class="flex-[1.5] min-w-[320px]">
              <UsageTable
                group={controller.session.query().group}
                window={controller.session.query().window}
                rows={summary()?.rows ?? []}
                onGroup={(group) => {
                  void controller.setGroup(group);
                }}
                onWindow={(window) => {
                  void controller.setWindow(window);
                }}
              />
            </View>
            <View class="flex-1 min-w-[240px]">
              <UsageDaily days={summary()?.daily ?? []} />
            </View>
          </View>
        </View>
      </Scroll>
      <UsageEditor
        controller={controller}
        projects={
          controller.projects().length > 0
            ? controller.projects()
            : (props.projects ?? [])
        }
        tasks={controller.tasks()}
      />
      <UsageDeleteDialog
        open={controller.deleteId() != null}
        onCancel={() => controller.deleteId.set(null)}
        onConfirm={() => {
          void controller.confirmDelete();
        }}
      />
    </View>
  );
}
