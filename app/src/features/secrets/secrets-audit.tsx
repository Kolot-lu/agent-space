import { Text, View } from "nsh";
import { Chip, SelectField, StatusPill } from "../../ui";
import { formatClockHm } from "../../ui";
import { SecretMaskLine } from "./secret-mask-line";
import { outcomeKind, outcomeLabel } from "./secrets-copy";
import type { SecretsController } from "./secrets-controller";

/** Audit tab: filters and the secret-use log. */
export function SecretsAudit(props: {
  readonly controller: SecretsController;
}) {
  const controller = props.controller;
  const rows = () =>
    controller.uses().filter((row) => {
      if (
        controller.filterSecret() !== "all" &&
        row.secret_name !== controller.filterSecret()
      ) {
        return false;
      }
      if (
        controller.filterAgent() !== "all" &&
        (row.agent_name ?? "") !== controller.filterAgent()
      ) {
        return false;
      }
      return true;
    });
  const secretOptions = () => [
    { value: "all", label: "All secrets" },
    ...unique(controller.secrets().map((secret) => secret.name)).map((name) => ({
      value: name,
      label: name,
    })),
  ];
  const agentOptions = () => [
    { value: "all", label: "All agents" },
    ...unique(
      controller
        .agents()
        .filter((agent) => agent.removed_at == null)
        .map((agent) => agent.name),
    ).map((name) => ({ value: name, label: name })),
  ];
  return (
    <View testID="secrets-audit" class="gap-3">
      <View class="flex-row items-end gap-3 flex-wrap">
        <View class="w-[200px]">
          <SelectField
            label="Secret"
            value={controller.filterSecret()}
            options={secretOptions()}
            onChange={controller.filterSecret.set}
            testID="secrets-audit-secret"
          />
        </View>
        <View class="w-[160px]">
          <SelectField
            label="Agent"
            value={controller.filterAgent()}
            options={agentOptions()}
            onChange={controller.filterAgent.set}
            testID="secrets-audit-agent"
          />
        </View>
      </View>
      <View class="bg-card border border-border rounded-(--radius-panel) overflow-hidden">
        <View class="flex-row items-center px-3.5 py-2 border-b border-border gap-2">
          <Head class="w-[8%] flex-none" label="Time" />
          <Head class="w-[20%] flex-none" label="Secret" />
          <Head class="w-[11%] flex-none" label="Agent" />
          <Head class="flex-1 min-w-0" label="Command" />
          <Head class="w-[8%] flex-none" label="Task" />
          <Head class="w-[16%] flex-none" label="Result" />
        </View>
        <If when={rows().length === 0}>
          <Text
            testID="secrets-audit-empty"
            class="px-3.5 py-4 text-[13px] text-muted-foreground"
          >
            No secret uses match these filters.
          </Text>
        </If>
        <Each of={rows()} key={(row) => `${row.secret}:${row.at}`}>
          {(row) => (
            <View
              testID={`secrets-audit-row-${row().secret_name}`}
              class="flex-row items-center px-3.5 py-2 border-b border-border gap-2"
            >
              <Text class="w-[8%] flex-none font-mono text-[12px] text-fg-3">
                {formatClockHm(row().at)}
              </Text>
              <Text class="w-[20%] flex-none font-mono text-[12px] font-semibold text-foreground">
                {row().secret_name}
              </Text>
              <Text class="w-[11%] flex-none text-[12px] text-foreground">
                {row().agent_name ?? "—"}
              </Text>
              <View class="flex-1 min-w-0 flex-row items-center gap-1 flex-wrap">
                <If when={(row().command ?? "").includes("‹secret:")}>
                  <Chip
                    label={`‹secret: ${row().secret_name}›`}
                    icon="key"
                    mono
                  />
                </If>
                <Text class="font-mono text-[12px] text-foreground truncate">
                  {row().command ?? "—"}
                </Text>
              </View>
              <Text class="w-[8%] flex-none font-mono text-[12px] text-fg-3">
                {row().task ?? "—"}
              </Text>
              <View class="w-[16%] flex-none">
                <StatusPill
                  kind={outcomeKind(row())}
                  label={outcomeLabel(row())}
                />
              </View>
            </View>
          )}
        </Each>
      </View>
      <MaskedPreview uses={controller.uses()} />
    </View>
  );
}

function MaskedPreview(props: {
  readonly uses: ReturnType<SecretsController["uses"]>;
}) {
  const samples = () =>
    props.uses
      .filter((row) => row.outcome !== "denied")
      .slice(0, 2)
      .map(
        (row) =>
          `${row.agent_name ?? "agent"} · connecting with ‹secret: ${row.secret_name}›`,
      );
  return (
    <View class="gap-1.5">
      <Text class="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
        Masked in agent output
      </Text>
      <View class="bg-card border border-border rounded-(--radius-panel) px-3 py-2 gap-1.5">
        <If when={samples().length === 0}>
          <Text class="text-[12px] text-fg-3">
            Injected values appear as ‹secret: NAME› chips.
          </Text>
        </If>
        <Each of={samples()}>
          {(line) => <SecretMaskLine text={line()} />}
        </Each>
      </View>
    </View>
  );
}

function Head(props: { readonly label: string; readonly class: string }) {
  return (
    <Text
      class={`${props.class} text-[11px] font-semibold uppercase tracking-wide text-muted-foreground`}
    >
      {props.label}
    </Text>
  );
}

function unique(values: readonly string[]): string[] {
  return [...new Set(values.filter((value) => value !== ""))];
}
