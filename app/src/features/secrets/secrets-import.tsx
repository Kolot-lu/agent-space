import { Scroll, Text, View, signal } from "nsh";
import type { EnvFindingDto } from "../../generated";
import {
  AppDialog,
  Button,
  Checkbox,
  SelectField,
  TextInput,
} from "../../ui";
import type { SecretsController } from "./secrets-controller";

type KeyDraft = {
  readonly name: string;
  selected: boolean;
  description: string;
  readonly imported: boolean;
  readonly valid: boolean;
};

type ImportProps = {
  readonly controller: SecretsController;
  readonly repoName: (id: string) => string;
};

/** Import-from-.env sheet: file list, keys, environment, keep or delete. */
export function SecretsImport(props: ImportProps) {
  const controller = props.controller;
  return (
    <AppDialog
      open={controller.importOpen()}
      accessibilityLabel="Import from .env"
      onOpenChange={(event) => {
        if (!event.open) {
          controller.closeImport();
        }
      }}
      class="m-auto w-[860px] h-[640px] max-h-full gap-3 rounded-(--radius-panel) bg-card p-5"
    >
      <If when={controller.importOpen()}>
        <SecretsImportBody {...props} />
      </If>
    </AppDialog>
  );
}

function SecretsImportBody(props: ImportProps) {
  const controller = props.controller;
  const selected = signal(0);
  const env = signal("dev");
  const keep = signal(true);
  const drafts = signal<KeyDraft[]>([]);

  const files = () =>
    controller.findings().filter((file) => !file.example);
  const file = () => files()[selected()] ?? files()[0];

  const pick = (index: number): void => {
    selected.set(index);
    const next = files()[index];
    if (next == null) {
      drafts.set([]);
      return;
    }
    env.set(next.env === "" ? "dev" : next.env);
    drafts.set(draftsOf(next));
  };
  pick(0);

  return (
      <View testID="secrets-import" class="flex-1 min-h-0 gap-3">
        <Text class="text-[16px] font-semibold text-foreground">
          Import from .env
        </Text>
        <Text class="text-[13px] text-muted-foreground">
          Values are read once into the OS keychain and never shown to agents.
          Add a description so agents know what each key is for.
        </Text>
        <View class="flex-row gap-4 flex-1 min-h-0">
          <Scroll
            class="w-[220px] flex-none"
            contentClass="gap-1"
            accessibilityLabel="Discovered files"
          >
            <Text class="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
              Found in repositories
            </Text>
            <Each of={files()} key={(row) => `${row.repo}:${row.relative}`}>
              {(row, index) => (
                <Button
                  label={`${props.repoName(row().repo)}/${row().relative}`}
                  size="sm"
                  variant={index() === selected() ? "default" : "ghost"}
                  icon="file"
                  testID={`secrets-import-file-${row().relative}`}
                  accessibilityLabel={`${row().keys.length} keys · repo ${props.repoName(row().repo)}`}
                  onPress={() => pick(index())}
                  class="justify-start w-full"
                />
              )}
            </Each>
          </Scroll>
          <View class="flex-1 min-w-0 min-h-0 gap-2">
            <View class="flex-row items-end gap-2">
              <Text class="flex-1 font-mono text-[13px] font-semibold text-foreground">
                {importFileLabel(file(), props.repoName)}
              </Text>
              <View class="w-[120px]">
                <SelectField
                  label="Environment"
                  value={env()}
                  options={envOptions(env())}
                  onChange={env.set}
                  testID="secrets-import-env"
                />
              </View>
            </View>
            <Scroll class="flex-1 min-h-0" testID="secrets-import-keys">
            <Each of={drafts()} key={(row) => row.name}>
              {(row) => (
                <View class="flex-row items-center gap-2 py-1 border-b border-border">
                  <Checkbox
                    checked={row().selected}
                    accessibilityLabel={`Import ${row().name}`}
                    testID={`secrets-import-key-${row().name}`}
                    disabled={!row().valid}
                    onChange={(checked) => {
                      drafts.set(
                        drafts().map((item) =>
                          item.name === row().name
                            ? { ...item, selected: checked }
                            : item,
                        ),
                      );
                    }}
                  />
                  <Text class="w-[160px] font-mono text-[12px] font-semibold text-foreground">
                    {row().name}
                  </Text>
                  <View class="flex-1">
                    <TextInput
                      value={row().description}
                      accessibilityLabel={`Description for ${row().name}`}
                      testID={`secrets-import-desc-${row().name}`}
                      onChange={(value) => {
                        drafts.set(
                          drafts().map((item) =>
                            item.name === row().name
                              ? { ...item, description: value }
                              : item,
                          ),
                        );
                      }}
                    />
                  </View>
                  <Text class="w-[90px] text-[12px] text-fg-3 text-right">
                    {noteOf(row())}
                  </Text>
                </View>
              )}
            </Each>
            </Scroll>
            <View class="gap-1.5" accessibilityLabel="After import">
              <Checkbox
                checked={keep()}
                testID="secrets-import-keep"
                onChange={() => keep.set(true)}
              >
                <Text class="text-[13px] text-foreground">
                  Keep file (hidden from agents)
                </Text>
              </Checkbox>
              <Checkbox
                checked={!keep()}
                testID="secrets-import-delete"
                onChange={() => keep.set(false)}
              >
                <Text class="text-[13px] text-foreground">
                  Delete the file after import
                </Text>
              </Checkbox>
            </View>
          </View>
        </View>
        <View class="flex-row items-center gap-2">
          <Text class="flex-1 text-[12px] text-muted-foreground">
            {`${selectedCount(drafts())} keys selected`}
          </Text>
          <Button
            label="Cancel"
            testID="secrets-import-cancel"
            onPress={controller.closeImport}
          />
          <Button
            label={`Import ${selectedCount(drafts())} keys`}
            variant="primary"
            testID="secrets-import-confirm"
            onPress={() => {
              const current = file();
              if (current == null) {
                return;
              }
              const items = drafts()
                .filter((row) => row.selected && row.valid)
                .map((row) => ({
                  name: row.name,
                  description: row.description,
                }));
              void controller.runImport({
                repo: current.repo,
                relative: current.relative,
                env: env(),
                items,
                overwrite: drafts().some((row) => row.selected && row.imported),
                deleteSource: !keep(),
              });
            }}
          />
        </View>
      </View>
  );
}

function importFileLabel(
  file: EnvFindingDto | undefined,
  repoName: (id: string) => string,
): string {
  if (file == null) {
    return "";
  }
  return `${repoName(file.repo)}/${file.relative}`;
}

function draftsOf(file: EnvFindingDto): KeyDraft[] {
  return file.keys.map((key) => ({
    name: key.name,
    selected: key.valid_name && !key.imported,
    description: "",
    imported: key.imported,
    valid: key.valid_name,
  }));
}

function envOptions(current: string): { value: string; label: string }[] {
  const values = ["dev", "test"];
  if (!values.includes(current)) {
    values.push(current);
  }
  return values.map((value) => ({ value, label: value }));
}

function noteOf(row: KeyDraft): string {
  if (!row.valid) {
    return "Not secret";
  }
  if (row.imported) {
    return "Already stored";
  }
  return "New";
}

function selectedCount(rows: readonly KeyDraft[]): number {
  return rows.filter((row) => row.selected && row.valid).length;
}
