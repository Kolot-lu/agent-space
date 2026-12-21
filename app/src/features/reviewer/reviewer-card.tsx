import { Text, View, effect, signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import { getReviewerPolicy, setReviewerPolicy } from "../../api/reviewer";
import type { ModelChoice, ModelOption, Project, ProviderInfo } from "../../generated";
import { Banner, Button, Icon, Panel, SelectField, Switch } from "../../ui";
import { createModelCatalog } from "../settings/model-catalog";
import { ModelPicker } from "../settings/model-picker";
import {
  REVIEWER_NOTE,
  REVIEWER_SAVE,
  REVIEWER_SUBTITLE,
  REVIEWER_SUGGESTED,
  REVIEWER_TITLE,
} from "./reviewer-copy";

export type ReviewerCardProps = {
  readonly client: DaemonClient;
  readonly project: Project;
};

/**
 * Project settings → Autonomy: reviewer on/off, suggested or pinned model.
 */
export function ReviewerCard(props: ReviewerCardProps) {
  const catalog = createModelCatalog(props.client);
  const enabled = signal(false);
  const suggested = signal(true);
  const choice = signal<ModelChoice | null>(null);
  const loaded = signal(false);
  const saving = signal(false);
  const loadError = signal<string | null>(null);
  const saveError = signal<string | null>(null);

  effect(() => {
    void loadCard(props.client, props.project.id, catalog, {
      enabled,
      suggested,
      choice,
      loaded,
      loadError,
    });
  });

  async function save(): Promise<void> {
    saving.set(true);
    saveError.set(null);
    try {
      const picked = suggested() ? undefined : (choice() ?? undefined);
      await setReviewerPolicy(props.client, props.project.id, enabled(), picked);
    } catch (caught) {
      saveError.set(errorMessage(caught));
    } finally {
      saving.set(false);
    }
  }

  function pickSuggested(value: string): void {
    if (value === "suggested") {
      suggested.set(true);
      return;
    }
    suggested.set(false);
    void ensureChoice(catalog, choice, loadError);
  }

  return (
    <Panel testID="reviewer-card" class="px-4 py-3.5 gap-3">
      <View class="flex-row items-center gap-2.5">
        <Icon name="eye" size={16} color="fg-2" decorative />
        <View class="flex-1 min-w-0 gap-0.5">
          <Text class="text-[13px] font-semibold text-foreground">{REVIEWER_TITLE}</Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            {REVIEWER_SUBTITLE}
          </Text>
        </View>
        <Switch
          testID="reviewer-enabled"
          checked={enabled()}
          disabled={!loaded() || saving()}
          accessibilityLabel={REVIEWER_TITLE}
          onChange={(next) => enabled.set(next)}
        />
      </View>
      <If when={loadError() != null}>
        <ErrorBanner testID="reviewer-load-error" message={() => loadError() ?? ""} />
      </If>
      <If when={loaded()}>
        <SelectField
          label="Reviewer model"
          value={suggested() ? "suggested" : "picked"}
          options={[
            { value: "suggested", label: REVIEWER_SUGGESTED },
            { value: "picked", label: "Choose a model" },
          ]}
          onChange={pickSuggested}
          disabled={saving()}
          testID="reviewer-choice"
        />
        <If when={!suggested() ? choice() : null}>
          {(picked) => (
            <ModelPicker
              value={picked()}
              providers={catalog.providers() ?? []}
              models={catalog.modelsFor(picked().provider)}
              disabled={saving()}
              testID="reviewer-model"
              onChange={(value) => choice.set(value)}
              onProviderChange={(provider) => {
                void catalog.loadModels(provider);
              }}
            />
          )}
        </If>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">{REVIEWER_NOTE}</Text>
        <Button
          label={REVIEWER_SAVE}
          variant="primary"
          testID="reviewer-save"
          busy={saving()}
          disabled={saving() || !loaded()}
          onPress={() => void save()}
          class="self-start"
        />
        <If when={saveError() != null}>
          <ErrorBanner
            testID="reviewer-save-error"
            message={() => saveError() ?? ""}
          />
        </If>
      </If>
    </Panel>
  );
}

function ErrorBanner(props: {
  readonly testID: string;
  readonly message: () => string;
}) {
  return (
    <Banner
      tone="fail"
      testID={props.testID}
      class="rounded-(--radius) border border-border"
    >
      <Text class="text-[13px] leading-[18px] text-foreground">{props.message()}</Text>
    </Banner>
  );
}

type LoadSignals = {
  readonly enabled: { set: (value: boolean) => void };
  readonly suggested: { set: (value: boolean) => void };
  readonly choice: { set: (value: ModelChoice | null) => void };
  readonly loaded: { set: (value: boolean) => void };
  readonly loadError: { set: (value: string | null) => void };
};

async function loadCard(
  client: DaemonClient,
  projectId: string,
  catalog: ReturnType<typeof createModelCatalog>,
  signals: LoadSignals,
): Promise<void> {
  signals.loadError.set(null);
  try {
    const policy = await getReviewerPolicy(client, projectId);
    signals.enabled.set(policy.enabled);
    if (policy.choice != null) {
      signals.suggested.set(false);
      signals.choice.set(policy.choice);
      await catalog.loadProviders();
      await catalog.loadModels(policy.choice.provider);
    } else {
      signals.suggested.set(true);
    }
    signals.loaded.set(true);
  } catch (caught) {
    signals.loadError.set(errorMessage(caught));
  }
}

async function ensureChoice(
  catalog: ReturnType<typeof createModelCatalog>,
  choice: { (): ModelChoice | null; set: (value: ModelChoice | null) => void },
  loadError: { set: (value: string | null) => void },
): Promise<void> {
  try {
    if (choice() != null) {
      await catalog.loadModels(choice()!.provider);
      return;
    }
    const providers = catalog.providers() ?? (await catalog.loadProviders());
    const first = firstReady(providers);
    if (first == null) {
      return;
    }
    const models = await catalog.loadModels(first.id);
    const model = models[0];
    if (model == null) {
      return;
    }
    choice.set(choiceOf(first.id, model));
  } catch (caught) {
    loadError.set(errorMessage(caught));
  }
}

function firstReady(providers: readonly ProviderInfo[]): ProviderInfo | null {
  return providers.find((row) => row.availability === "available") ?? null;
}

function choiceOf(provider: string, model: ModelOption): ModelChoice {
  const next: ModelChoice = { provider, model: model.id };
  if (model.reasoning_efforts[0] != null) {
    next.reasoning_effort = model.reasoning_efforts[0];
  }
  return next;
}
