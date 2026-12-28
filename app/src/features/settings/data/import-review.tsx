import { Text, View } from "nsh";
import type { ImportMode, ProjectPreview } from "../../../generated";
import {
  Button,
  Chip,
  Icon,
  Panel,
  SegmentedControl,
  formatByteSize,
} from "../../../ui";
import { ArchiveDialogFooter, ArchiveError } from "./archive-dialog";
import { baseName, dryRunSummary, modeHint } from "./archive-format";
import type { ImportController } from "./import-controller";
import { RepoCell } from "./import-repo-cell";

const MODES = [
  { value: "merge", label: "Merge" },
  { value: "copy", label: "Import as copy" },
  { value: "replace", label: "Replace" },
] as const;

export type ImportReviewProps = { readonly controller: ImportController };

/** Dry-run review: file facts, per-project mode and repository, secrets, summary. */
export function ImportReview(props: ImportReviewProps) {
  const c = props.controller;
  const preview = () => c.preview();
  const secrets = (): string[] =>
    (preview()?.projects ?? []).flatMap((project) =>
      project.secrets_missing.map((name) => `${name} · ${project.name}`),
    );
  return (
    <View>
      <View class="px-[18px] pt-2.5 pb-4 gap-3.5">
        <ArchiveError id="import-error" message={c.error} />
        <FileFacts controller={c} />
        <Panel class="overflow-hidden" testID="import-projects">
          <View class="flex-row px-2.5 py-1.5 bg-surface-2 border-b border-border">
            <Text class="w-[22%] text-[12px] text-fg-3">Project</Text>
            <Text class="w-[40%] text-[12px] text-fg-3">Already on this computer</Text>
            <Text class="w-[38%] text-[12px] text-fg-3">Repository</Text>
          </View>
          <Each of={preview()?.projects ?? []}>
            {(project) => <ProjectRow controller={c} project={project()} />}
          </Each>
        </Panel>
        <If when={secrets().length > 0}>
          <View testID="import-secrets" class="gap-1">
            <View class="flex-row items-center gap-1.5">
              <Icon name="key" size={12} color="foreground" decorative />
              <Text class="text-[13px] font-medium text-foreground">Secrets to fill in later</Text>
            </View>
            <Text class="text-[12px] text-fg-3">
              Secrets are never in export files. Agents that need one will ask; you can also add
              them in Secrets.
            </Text>
            <View class="flex-row flex-wrap gap-1.5 pt-1">
              <Each of={secrets()}>
                {(label) => <Chip label={label()} mono />}
              </Each>
            </View>
          </View>
        </If>
        <Panel
          testID="import-dry-run"
          class="flex-row items-start gap-2 px-3 py-2.5 border-accent bg-accent-soft"
        >
          <Icon name="list" size={16} color="foreground" decorative />
          <Text class="flex-1 text-[13px] leading-[18px] text-foreground">
            <Text class="font-semibold">Dry run: </Text>
            {() => (preview() == null ? "" : dryRunSummary(preview()!, c.modes()))}
          </Text>
        </Panel>
      </View>
      <ArchiveDialogFooter note="A backup is made before importing.">
        <Button label="Cancel" testID="import-cancel" onPress={() => c.close()} />
        <Button
          label="Import"
          variant="primary"
          testID="import-start"
          disabled={c.importCount() === 0}
          onPress={() => {
            void c.start();
          }}
        />
      </ArchiveDialogFooter>
    </View>
  );
}

function FileFacts(props: ImportReviewProps) {
  const c = props.controller;
  const preview = () => c.preview();
  return (
    <Panel class="flex-row flex-wrap items-center gap-2.5 px-3 py-2.5 bg-surface-2">
      <Icon name="file" size={16} color="foreground" decorative />
      <View class="flex-1 min-w-[260px]">
        <Text testID="import-file-name" class="text-[12px] font-mono text-foreground">
          {() => baseName(c.path())}
        </Text>
        <Text class="text-[12px] text-fg-3">
          {() =>
            preview() == null
              ? ""
              : `${formatByteSize(preview()!.size_bytes)} · exported ${preview()!.exported_at.slice(0, 10)} on ${preview()!.source.device_name}`}
        </Text>
      </View>
      <Chip label={`Format v${preview()?.format_version ?? 1}`} />
      <Chip label={`Kolot Agent Space ${preview()?.app_version ?? ""}`} />
      <Chip label={`${preview()?.projects.length ?? 0} projects`} />
      <Button
        label="Choose another…"
        size="sm"
        testID="import-choose-another"
        onPress={() => c.chooseAnother()}
      />
    </Panel>
  );
}

function ProjectRow(props: {
  readonly controller: ImportController;
  readonly project: ProjectPreview;
}) {
  const c = props.controller;
  const project = props.project;
  const mode = (): ImportMode => c.modes()[project.id] ?? "copy";
  return (
    <View testID={`import-row-${project.id}`} class="flex-row items-start px-2.5 py-2.5 border-t border-border">
      <View class="w-[22%] pr-2 gap-0.5">
        <Text class="text-[13px] font-semibold text-foreground">{project.name}</Text>
        <If when={project.upgrades.length > 0}>
          <Text class="text-[12px] text-fg-3">Older format, upgraded on import</Text>
        </If>
      </View>
      <View class="w-[40%] pr-2 gap-1">
        <If when={project.id_conflict}>
          <SegmentedControl
            options={MODES}
            value={mode() === "skip" ? "copy" : mode()}
            testID={`import-mode-${project.id}`}
            accessibilityLabel={`If ${project.name} already exists`}
            onChange={(next) => c.setMode(project.id, next)}
          />
          <Text class="text-[12px] text-fg-3">{() => modeHint(project.name, mode())}</Text>
        </If>
        <If when={!project.id_conflict}>
          <View class="flex-row items-center gap-1.5">
            <Chip label="New" tone="default" testID={`import-new-${project.id}`} />
            <If when={project.name_conflict}>
              <Text class="text-[12px] text-fg-3">A project with this name exists</Text>
            </If>
          </View>
        </If>
      </View>
      <View class="w-[38%] gap-1.5">
        <If when={mode() === "merge" && project.id_conflict}>
          <Text class="text-[12px] text-fg-3">The existing repositories are kept as they are.</Text>
        </If>
        <If when={!(mode() === "merge" && project.id_conflict)}>
          <Each of={project.repos}>
            {(repo) => <RepoCell controller={c} project={project} repo={repo()} />}
          </Each>
          <If when={project.repos.length === 0}>
            <Text class="text-[12px] text-fg-3">No repositories in the file.</Text>
          </If>
        </If>
      </View>
    </View>
  );
}
