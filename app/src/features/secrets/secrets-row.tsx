import { Clipboard, Text, View } from "nsh";
import type { SecretDto, SecretUseDto } from "../../generated";
import { Button, Chip, IconButton } from "../../ui";
import { formatRelativeTime } from "../storage/format";
import { lastUseOf } from "./secrets-groups";
import { roleLabels, scopeLabel } from "./secrets-copy";
import type { SecretsController } from "./secrets-controller";

/** One secret row: name, hidden value, source, roles, last use, actions. */
export function SecretsRow(props: {
  readonly secret: SecretDto;
  readonly controller: SecretsController;
  readonly nowMs: number;
}) {
  const secret = props.secret;
  const controller = props.controller;
  const shown = () => controller.revealed()[secret.id];
  const last = () => lastUseOf(secret.id, controller.uses());
  return (
    <View
      testID={`secrets-row-${secret.name}`}
      class="flex-row items-start px-3.5 py-2.5 border-b border-border gap-2 overflow-visible"
    >
      <View class="w-[27%] flex-none min-w-0 gap-0.5">
        <Text class="font-mono text-[13px] font-semibold text-foreground">
          {secret.name}
        </Text>
        <Text class="text-[12px] text-muted-foreground">{secret.description}</Text>
      </View>
      <View class="w-[17%] flex-none min-w-0 gap-0.5">
        <If
          when={shown() != null}
          else={
            <View class="flex-row items-center gap-1.5">
              <Text
                class="font-mono text-[12px] text-fg-3"
                accessibilityLabel="Value hidden"
              >
                ••••••
              </Text>
              <Button
                label="Reveal"
                size="sm"
                variant="ghost"
                icon="eye"
                testID={`secrets-reveal-${secret.name}`}
                onPress={() => {
                  void controller.reveal(secret.id);
                }}
              />
            </View>
          }
        >
          <Text
            testID={`secrets-value-${secret.name}`}
            class="font-mono text-[12px] text-foreground truncate"
          >
            {shown() ?? ""}
          </Text>
          <View class="flex-row items-center gap-1">
            <Button
              label="Copy"
              size="sm"
              variant="ghost"
              testID={`secrets-copy-${secret.name}`}
              onPress={() => {
                void Clipboard.writeText(shown() ?? "");
              }}
            />
            <Button
              label="Hide"
              size="sm"
              variant="ghost"
              testID={`secrets-hide-${secret.name}`}
              onPress={() => controller.hide(secret.id)}
            />
          </View>
          <Text class="text-[11px] text-fg-3">OS authentication · hides in 30 s</Text>
        </If>
      </View>
      <Text class="w-[14%] flex-none font-mono text-[12px] text-foreground truncate">
        {secret.source ?? "—"}
      </Text>
      <View class="w-[17%] flex-none flex-row flex-wrap gap-1">
        <Chip
          label={scopeLabel(secret, controller.repoName)}
          icon={secret.scope.kind === "repo" ? "branch" : "folder"}
        />
        <Each of={roleLabels(secret.roles)}>
          {(role) => (
            <Chip
              label={role()}
              selected={role() === "All roles"}
              tone={role() === "Not granted" ? "warning" : "default"}
            />
          )}
        </Each>
      </View>
      <View class="w-[15%] flex-none min-w-0">
        <If
          when={last() != null}
          else={<Text class="text-[12px] text-fg-3">Never</Text>}
        >
          <Text class="text-[12px] text-foreground">
            {last()?.agent_name ?? "agent"}
          </Text>
          <Text class="font-mono text-[11px] text-fg-3 truncate">
            {last()?.command ?? ""}
          </Text>
          <Text class="text-[11px] text-fg-3">
            {lastUseWhen(last(), props.nowMs)}
          </Text>
        </If>
      </View>
      <View class="w-[96px] flex-none flex-row justify-end gap-0.5">
        <IconButton
          icon="pencil"
          size="sm"
          variant="ghost"
          accessibilityLabel={`Edit ${secret.name}`}
          testID={`secrets-edit-${secret.name}`}
          onPress={() => controller.openEdit(secret.id)}
        />
        <IconButton
          icon="refresh"
          size="sm"
          variant="ghost"
          accessibilityLabel={`Rotate ${secret.name}`}
          testID={`secrets-rotate-${secret.name}`}
          onPress={() => controller.openRotate(secret.id)}
        />
        <IconButton
          icon="trash"
          size="sm"
          variant="ghost"
          accessibilityLabel={`Delete ${secret.name}`}
          testID={`secrets-delete-${secret.name}`}
          onPress={() => controller.openDelete(secret.id)}
        />
      </View>
    </View>
  );
}

function lastUseWhen(row: SecretUseDto | undefined, nowMs: number): string {
  if (row == null) {
    return "";
  }
  return formatRelativeTime(row.at, nowMs);
}
