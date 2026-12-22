import { Text, View, signal, type JSX } from "nsh";
import type { ForgeRepoDto } from "../../../generated";
import { Button, Chip, Panel, Switch, TextInput } from "../../../ui";
import type { IntegrationsController } from "./integrations-controller";
import { IMPORT_LABEL_DEFAULT, toggleValue, type ToggleKey } from "./integrations-model";

const TOGGLES: readonly {
  readonly key: ToggleKey;
  readonly title: string;
  readonly hint?: string;
}[] = [
  {
    key: "pr_on_approve",
    title: "Open a pull request on approve",
    hint: "“Approve & merge” opens a PR and merges when CI is green.",
  },
  {
    key: "comments_to_fix_tasks",
    title: "PR review comments → fix tasks",
    hint: "Each unresolved comment thread becomes a fix task for the author role.",
  },
  { key: "require_ci_green", title: "Require CI green before merge" },
  {
    key: "delete_branch_after_merge",
    title: "Delete the branch after merge",
    hint: "Only branches KAS pushed for the task.",
  },
];

/** Project block: repository mapping, issue import and the four switches. */
export function IntegrationsOptions(props: {
  readonly controller: IntegrationsController;
  readonly projectName: string;
}) {
  const { controller } = props;
  const settings = () => controller.view()?.settings;
  const label = signal<string | null>(null);
  const draft = () => label() ?? settings()?.import_label ?? "";
  const importOn = () => settings()?.import_label != null;
  return (
    <Panel testID="integrations-options" class="px-4 py-1">
      <Text class="pt-3 pb-0.5 text-[14px] font-semibold text-foreground">
        {props.projectName}
      </Text>
      <Line>
        <Text class="flex-1 text-[13px] text-foreground">Repositories</Text>
        <View class="flex-row flex-wrap gap-2">
          <Each of={controller.view()?.repos ?? []} key={(repo: ForgeRepoDto) => repo.repo}>
            {(repo) => <RepoMapping controller={controller} repo={repo()} />}
          </Each>
        </View>
      </Line>
      <Line>
        <Copy
          title="Import issues with label"
          hint="Labelled issues become Todo tasks; closing the task closes the issue."
        />
        <TextInput
          testID="integrations-import-label"
          accessibilityLabel="Label"
          value={draft()}
          disabled={!importOn()}
          class="w-[140px]"
          onChange={label.set}
          onSubmit={(text) => {
            void controller.saveImportLabel(text);
          }}
          onBlur={() => {
            if (importOn() && label() != null && label() !== settings()?.import_label) {
              void controller.saveImportLabel(label());
            }
          }}
        />
        <Switch
          testID="integrations-import-switch"
          accessibilityLabel="Import issues"
          checked={importOn()}
          onChange={(on) => {
            label.set(null);
            void controller.saveImportLabel(on ? IMPORT_LABEL_DEFAULT : null);
          }}
        />
      </Line>
      <Each of={TOGGLES} key={(item: (typeof TOGGLES)[number]) => item.key}>
        {(item) => (
          <Line>
            <Copy title={item().title} hint={item().hint} />
            <Switch
              testID={`integrations-toggle-${item().key}`}
              accessibilityLabel={item().title}
              checked={toggleValue(settings()!, item().key)}
              onChange={(on) => {
                void controller.toggle(item().key, on);
              }}
            />
          </Line>
        )}
      </Each>
    </Panel>
  );
}

function RepoMapping(props: {
  readonly controller: IntegrationsController;
  readonly repo: ForgeRepoDto;
}) {
  const editing = signal(false);
  const text = signal("");
  const open = (): void => {
    text.set(props.repo.slug ?? "");
    editing.set(true);
  };
  const save = async (slug: string): Promise<void> => {
    await props.controller.saveOverride(props.repo.repo, slug);
    editing.set(false);
  };
  const name = props.repo.repo_name;
  return (
    <View class="flex-row items-center gap-1.5" testID={`integrations-repo-${name}`}>
      <If when={!editing()}>
        <Chip
          icon="branch"
          testID={`integrations-slug-${name}`}
          label={`${name} → ${props.repo.slug ?? "not mapped"}`}
          tone={props.repo.slug == null ? "warning" : "default"}
        />
        <If when={props.repo.mapped_from === "override"}>
          <Chip label="override" testID={`integrations-override-${name}`} />
        </If>
        <Button
          label={props.repo.slug == null ? "Map" : "Edit"}
          size="sm"
          variant="ghost"
          testID={`integrations-edit-${name}`}
          onPress={open}
        />
      </If>
      <If when={editing()}>
        <TextInput
          testID={`integrations-slug-input-${name}`}
          accessibilityLabel={`${name} repository path`}
          value={text()}
          class="w-[200px]"
          onChange={text.set}
          onSubmit={(value) => {
            void save(value);
          }}
        />
        <Button
          label="Save"
          size="sm"
          testID={`integrations-slug-save-${name}`}
          onPress={() => {
            void save(text());
          }}
        />
        <If when={props.repo.mapped_from === "override"}>
          <Button
            label="Use remote"
            size="sm"
            variant="ghost"
            testID={`integrations-slug-clear-${name}`}
            onPress={() => {
              void save("");
            }}
          />
        </If>
      </If>
    </View>
  );
}

function Line(props: { readonly children: JSX.Element }) {
  return (
    <View class="flex-row flex-wrap items-center gap-4 py-2.5 border-b border-border">
      {props.children}
    </View>
  );
}

function Copy(props: { readonly title: string; readonly hint?: string }) {
  return (
    <View class="flex-1 min-w-[200px]">
      <Text class="text-[13px] font-medium text-foreground">{props.title}</Text>
      <If when={props.hint != null}>
        <Text class="text-[12px] text-fg-3">{props.hint ?? ""}</Text>
      </If>
    </View>
  );
}
