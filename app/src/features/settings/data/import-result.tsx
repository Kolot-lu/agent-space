import { Text, View } from "nsh";
import type {
  EntityCount,
  ImportReport,
  ProjectImportReport,
  RepoReport,
} from "../../../generated";
import { Banner, Button, Chip, Icon, Panel, displayHomePath } from "../../../ui";
import { ArchiveDialogFooter } from "./archive-dialog";
import type { ImportController } from "./import-controller";

export type ImportResultProps = { readonly controller: ImportController };

function rows(counts: readonly EntityCount[], file: string): number {
  return counts.find((entry) => entry.file === file)?.rows ?? 0;
}

function repoLine(repo: RepoReport): string {
  switch (repo.outcome.type) {
    case "linked":
      return `${repo.name}: using ${displayHomePath(repo.outcome.path)}`;
    case "cloned":
      return `${repo.name}: cloned into ${displayHomePath(repo.outcome.path)}`;
    default:
      return `${repo.name}: still missing`;
  }
}

function summary(report: ImportReport): { ok: number; failed: number } {
  const failed = report.projects.filter((p) => p.outcome.type === "failed").length;
  const ok = report.projects.filter((p) => p.outcome.type === "imported").length;
  return { ok, failed };
}

/** Result of an import: per project outcome, repos, missing secrets, warnings. */
export function ImportResult(props: ImportResultProps) {
  const c = props.controller;
  const report = (): ImportReport | null => c.report();
  const counts = () => (report() == null ? { ok: 0, failed: 0 } : summary(report()!));
  return (
    <View>
      <View testID="import-result" class="px-[18px] pt-2.5 pb-4 gap-3">
        <View class="flex-row items-center gap-2">
          <Icon
            name={counts().failed > 0 ? "warn" : "check-circle"}
            size={16}
            color={counts().failed > 0 ? "s-wait" : "s-done"}
            decorative
          />
          <Text class="text-[13px] font-semibold text-foreground">
            {() =>
              counts().failed > 0
                ? `Imported ${counts().ok}, ${counts().failed} failed`
                : `Imported ${counts().ok} ${counts().ok === 1 ? "project" : "projects"}`}
          </Text>
        </View>
        <Each of={report()?.projects ?? []}>
          {(project) => (
            <ProjectReport
              project={project()}
              indexQueued={(report()?.index_queued.length ?? 0) > 0}
            />
          )}
        </Each>
        <If when={report()?.backup != null}>
          <Text testID="import-backup" class="text-[12px] text-fg-3">
            {() => `Backup before importing: ${report()?.backup ?? ""}`}
          </Text>
        </If>
      </View>
      <ArchiveDialogFooter>
        <Button label="Done" variant="primary" testID="import-done" onPress={() => c.close()} />
      </ArchiveDialogFooter>
    </View>
  );
}

function ProjectReport(props: {
  readonly project: ProjectImportReport;
  readonly indexQueued: boolean;
}) {
  const project = props.project;
  const outcome = project.outcome;
  return (
    <Panel testID={`import-result-${project.source}`} class="px-3 py-2.5 gap-1.5">
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-[13px] font-semibold text-foreground">{project.name}</Text>
        <Chip
          label={outcome.type === "imported" ? "Imported" : outcome.type === "skipped" ? "Skipped" : "Failed"}
          tone={outcome.type === "failed" ? "fail" : "default"}
        />
      </View>
      <If when={outcome.type === "failed"}>
        <Banner tone="fail" testID={`import-failed-${project.source}`} class="rounded-(--radius) border border-s-fail/40">
          <Text class="flex-1 text-[13px] leading-[18px] text-foreground">
            {outcome.type === "failed" ? outcome.message : ""}
          </Text>
        </Banner>
      </If>
      <If when={outcome.type === "imported"}>
        <Text class="text-[12px] text-fg-3">
          {outcome.type === "imported"
            ? `${rows(outcome.inserted, "tasks.jsonl")} tasks and ${rows(outcome.inserted, "rules.jsonl")} rules added` +
              (outcome.kept.length > 0 ? `, ${outcome.kept.reduce((n, e) => n + e.rows, 0)} rows kept` : "")
            : ""}
        </Text>
      </If>
      <Each of={project.repos}>
        {(repo) => <Text class="text-[12px] text-fg-3">{repoLine(repo())}</Text>}
      </Each>
      <If when={project.secrets_missing.length > 0}>
        <View class="flex-row flex-wrap items-center gap-1.5">
          <Text class="text-[12px] text-fg-3">Secrets to add:</Text>
          <Each of={project.secrets_missing}>{(name) => <Chip label={name()} mono />}</Each>
        </View>
      </If>
      <Each of={project.warnings}>
        {(warning) => <Text class="text-[12px] text-s-wait">{warning()}</Text>}
      </Each>
      <If when={outcome.type === "imported" && props.indexQueued}>
        <Text class="text-[12px] text-fg-3">The code index rebuild is queued.</Text>
      </If>
    </Panel>
  );
}
