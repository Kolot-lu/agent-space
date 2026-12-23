import { Text, View } from "nsh";
import type { AgentId } from "../../generated";
import { Banner, Button, IconButton, ProgressBar, type IconName } from "../../ui";
import type { BannerKind, BannerView } from "./banner-model";
import type { UpdatesController } from "./controller";

export type UpdateBannerProps = {
  readonly controller: UpdatesController;
  /** Readable name of an agent that did not resume. */
  readonly agentLabel?: (id: AgentId) => string;
  readonly onOpenAgent?: (id: AgentId) => void;
};

const ICON: Record<BannerKind, IconName> = {
  ready: "spark",
  draining: "spark",
  downloading: "download",
  applying: "refresh",
  applied: "check-circle",
  rolled_back: "x-circle",
  failed: "x-circle",
  app_ready: "spark",
  app_installing: "refresh",
};

function Steps(props: { readonly steps: readonly string[] }) {
  return (
    <View testID="update-steps" class="flex-row items-center gap-1.5 flex-wrap pt-0.5">
      <Each of={props.steps} key={(step: string) => step}>
        {(step, index) => (
          <>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">{step()}</Text>
            <If when={index() < props.steps.length - 1}>
              <Text class="text-[12px] text-fg-3" accessibilityElementsHidden>→</Text>
            </If>
          </>
        )}
      </Each>
    </View>
  );
}

function Body(props: UpdateBannerProps & { readonly view: BannerView }) {
  const view = props.view;
  return (
    <View class="gap-0.5">
      <Text testID="update-banner-title" class="text-[13px] leading-[18px] font-semibold text-foreground">
        {view.title}
      </Text>
      <If when={view.hint != null}>
        <Text testID="update-banner-hint" class="text-[12px] leading-[16px] text-muted-foreground">
          {view.hint ?? ""}
        </Text>
      </If>
      <If when={view.percent != null}>
        <View class="max-w-[320px] pt-1">
          <ProgressBar value={view.percent ?? 0} testID="update-progress" accessibilityLabel="Update download" />
        </View>
      </If>
      <If when={view.steps != null}>
        <Steps steps={view.steps ?? []} />
      </If>
      <If when={view.notResumed.length > 0}>
        <View testID="update-not-resumed" class="flex-row flex-wrap items-center gap-1">
          <Each of={view.notResumed} key={(id: AgentId) => id}>
            {(id) => (
              <Button
                label={props.agentLabel?.(id()) ?? id()}
                variant="link"
                size="sm"
                testID={`update-not-resumed-${id()}`}
                onPress={() => props.onOpenAgent?.(id())}
              />
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

/**
 * Strip under the top bar for the daemon update and the app's own update, with the
 * result of the last attempt and a muted line for a step that failed without ending it.
 */
export function UpdateBanner(props: UpdateBannerProps) {
  const controller = props.controller;
  const busy = () => controller.store.busy() != null;
  return (
    <>
      <If when={controller.view()}>
        {(view) => (
          <Banner
            tone={view().tone}
            icon={ICON[view().kind]}
            testID="update-banner"
            accessibilityLabel={view().title}
            actions={
              <Each of={view().actions} key={(action) => action.id}>
                {(action) =>
                  action().id === "dismiss" ? (
                    <IconButton
                      icon="x"
                      size="sm"
                      variant="ghost"
                      testID="update-dismiss"
                      accessibilityLabel="Dismiss"
                      onPress={() => void controller.press("dismiss")}
                    />
                  ) : (
                    <Button
                      label={action().label}
                      size="sm"
                      variant={action().primary === true ? "primary" : "default"}
                      testID={action().id === "update_now" ? "update-now" : `update-${action().id}`}
                      disabled={busy()}
                      busy={busy() && action().primary === true}
                      onPress={() => void controller.press(action().id)}
                    />
                  )
                }
              </Each>
            }
          >
            <Body {...props} view={view()} />
          </Banner>
        )}
      </If>
      <If when={controller.error()}>
        {(message) => (
          <View class="px-4 py-1 border-b border-border bg-surface-2">
            <Text testID="update-error" class="text-[12px] leading-[16px] text-muted-foreground">
              {`Update: ${message()}`}
            </Text>
          </View>
        )}
      </If>
    </>
  );
}
