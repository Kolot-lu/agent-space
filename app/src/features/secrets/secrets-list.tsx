import { Text, View, signal } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { Project } from "../../generated";
import { EmptyState, Icon } from "../../ui";
import { groupIsOpen, groupSecrets } from "./secrets-groups";
import { SecretsRow } from "./secrets-row";
import type { SecretsController } from "./secrets-controller";

/** Grouped secret tables for the Secrets tab. */
export function SecretsList(props: {
  readonly controller: SecretsController;
  readonly project: Project;
  readonly nowMs: number;
}) {
  const groups = () => groupSecrets(props.controller.secrets(), props.project);
  /** Explicit user choice per group; unset groups follow the size default. */
  const toggled = signal<Record<string, boolean>>({});
  const isOpen = (key: string, count: number): boolean =>
    groupIsOpen(toggled()[key], count);
  return (
    <View class="gap-3">
      <If when={groups().length === 0}>
        <EmptyState
          title="No secrets"
          description="Add a secret or import keys from a .env file."
          testID="secrets-empty"
        />
      </If>
      <Each of={groups()} key={(group) => group.key}>
        {(group) => (
          <View class="gap-1.5" testID={`secrets-group-${group().repo}-${group().env}`}>
            <NshButton
              testID={`secrets-group-toggle-${group().repo}-${group().env}`}
              accessibilityLabel={`${group().repo} ${group().env}, ${group().secrets.length} secrets`}
              onPress={() =>
                toggled.set({
                  ...toggled(),
                  [group().key]: !isOpen(group().key, group().secrets.length),
                })
              }
              class="flex-row items-center gap-2 py-1"
            >
              <Icon
                name={
                  isOpen(group().key, group().secrets.length)
                    ? "chev-down"
                    : "chev-right"
                }
                size={12}
                color="fg-3"
                decorative
              />
              <Text class="text-[13px] font-semibold text-foreground">
                {group().repo}
              </Text>
              <Text class="text-[12px] text-fg-3">{group().env}</Text>
              <Text class="text-[12px] text-fg-3">
                {`${group().secrets.length} ${group().secrets.length === 1 ? "secret" : "secrets"}`}
              </Text>
            </NshButton>
            <If when={isOpen(group().key, group().secrets.length)}>
            <View class="bg-card border border-border rounded-(--radius-panel) overflow-hidden">
              <View class="flex-row items-center px-3.5 py-2 border-b border-border gap-2">
                <Header class="w-[27%]" label="Name" />
                <Header class="w-[17%]" label="Value" />
                <Header class="w-[14%]" label="Source" />
                <Header class="w-[17%]" label="Scope · roles" />
                <Header class="w-[15%]" label="Last used" />
                <View class="w-[96px] flex-none" />
              </View>
              <Each of={group().secrets} key={(secret) => secret.id}>
                {(secret) => (
                  <SecretsRow
                    secret={secret()}
                    controller={props.controller}
                    nowMs={props.nowMs}
                  />
                )}
              </Each>
            </View>
            </If>
          </View>
        )}
      </Each>
      <Text class="text-[12px] text-fg-3">
        Reveal asks for OS authentication. Rotate stores a new value and lists
        commands that still use the old one.
      </Text>
    </View>
  );
}

function Header(props: { readonly label: string; readonly class: string }) {
  return (
    <Text
      class={`${props.class} flex-none text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground`}
    >
      {props.label}
    </Text>
  );
}
