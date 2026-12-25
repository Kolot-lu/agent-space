import { Text, View, effect, signal } from "nsh";
import { getStorage, type DaemonClient } from "../../api";
import type { Project, ProjectId, StorageReport } from "../../generated";
import { Icon, Panel, ProgressBar, ProjectIcon } from "../../ui";
import { formatStorageSize } from "./format";
import { waitUntilOpen } from "./wait-open";

export type ResourcesStorageSummaryProps = {
  readonly client: DaemonClient;
  readonly projects: readonly Project[];
  readonly onOpenProjectStorage?: (project: Project) => void;
};

type ProjectStorageRow = {
  readonly project: Project;
  readonly report: StorageReport | null;
};

/**
 * Settings › Resources storage totals. Scanning projects are listed, not summed.
 */
export function ResourcesStorageSummary(props: ResourcesStorageSummaryProps) {
  const rows = signal<readonly ProjectStorageRow[]>([]);

  effect(() => {
    const projects = props.projects;
    const client = props.client;
    void loadRows(client, projects).then((next) => rows.set(next));
  });

  const ready = () =>
    rows().filter((row) => row.report != null && !row.report.scanning);
  const maxBytes = () =>
    Math.max(1, ...ready().map((row) => row.report?.total_bytes ?? 0));

  return (
    <Panel testID="resources-storage" class="px-4 py-3 gap-2">
      <View class="flex-row items-center gap-2.5">
        <Icon name="database" size={16} color="fg-2" decorative />
        <Text
          testID="resources-storage-title"
          class="flex-1 text-[13px] font-semibold text-foreground"
        >
          {resourcesStorageTitle(rows().map((row) => row.report))}
        </Text>
        <Text class="text-[12px] text-fg-3 shrink-0">
          Agents’ worktrees, caches and temp. Clean up in each project’s Storage.
        </Text>
      </View>
      <Each of={[...rows()]} key={(row: ProjectStorageRow) => row.project.id}>
        {(row) => (
          <ProjectStorageLine
            row={row()}
            maxBytes={maxBytes()}
            onOpen={props.onOpenProjectStorage}
          />
        )}
      </Each>
    </Panel>
  );
}

function ProjectStorageLine(props: {
  readonly row: ProjectStorageRow;
  readonly maxBytes: number;
  readonly onOpen?: (project: Project) => void;
}) {
  const scanning = () =>
    props.row.report == null || props.row.report.scanning;
  const bytes = () => props.row.report?.total_bytes ?? 0;
  return (
    <View
      testID={`resources-storage-${props.row.project.id}`}
      class="flex-row items-center gap-2 h-[30px] w-full"
      onPress={() => props.onOpen?.(props.row.project)}
    >
      <ProjectIcon
        icon={props.row.project.icon}
        name={props.row.project.name}
        size={16}
      />
      <Text class="w-[150px] text-[13px] text-foreground">
        {props.row.project.name}
      </Text>
      <View class="flex-1 max-w-[220px]">
        <ProgressBar
          thick
          value={scanning() ? 0 : Math.round((bytes() / props.maxBytes) * 100)}
        />
      </View>
      <Text
        class="w-[76px] text-right text-[13px] font-semibold text-foreground tabular-nums"
        style={{ numberOfLines: 1 }}
      >
        {scanning() ? "Scanning…" : formatStorageSize(bytes())}
      </Text>
      <Icon
        name="chev-right"
        size={12}
        color="fg-3"
        accessibilityLabel={`Open ${props.row.project.name} storage`}
      />
    </View>
  );
}

async function loadRows(
  client: DaemonClient,
  projects: readonly Project[],
): Promise<ProjectStorageRow[]> {
  await waitUntilOpen(client);
  const rows: ProjectStorageRow[] = [];
  for (const project of projects) {
    try {
      const report = await getStorage(client, project.id as ProjectId);
      rows.push({ project, report });
    } catch {
      rows.push({ project, report: null });
    }
  }
  return rows;
}

export function resourcesStorageTitle(
  reports: readonly (StorageReport | null)[],
): string {
  const ready = reports.filter(
    (report): report is StorageReport => report != null && !report.scanning,
  );
  const total = ready.reduce((sum, report) => sum + report.total_bytes, 0);
  const disk = ready[0]?.volume_free_bytes ?? 0;
  const noun = ready.length === 1 ? "project" : "projects";
  return `Storage: ${formatStorageSize(total)} across ${ready.length} ${noun} · disk ${formatStorageSize(disk)} free`;
}
