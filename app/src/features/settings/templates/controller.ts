import { signal } from "nsh";
import {
  errorMessage,
  getTemplate,
  listTemplates,
  removeTemplate,
  type DaemonClient,
  type TemplateDto,
  type TemplateSummaryDto,
} from "../../../api";
import { matchesTab, type TemplateTab } from "./model";

export type TemplatesController = ReturnType<typeof createTemplatesController>;

/** Gallery state: the list, the tab, the selected card and its detail. */
export function createTemplatesController(getClient: () => DaemonClient | null) {
  const templates = signal<readonly TemplateSummaryDto[]>([]);
  const tab = signal<TemplateTab>("all");
  const selectedId = signal<string | null>(null);
  const detail = signal<TemplateDto | null>(null);
  const loading = signal(false);
  const error = signal<string | null>(null);
  let ticket = 0;

  const visible = () => templates().filter((item) => matchesTab(item, tab()));
  const selected = () => templates().find((item) => item.id === selectedId()) ?? null;

  async function loadDetail(id: string): Promise<void> {
    const client = getClient();
    const mine = ++ticket;
    detail.set(null);
    if (client == null) {
      return;
    }
    try {
      const next = await getTemplate(client, id);
      if (mine === ticket) {
        detail.set(next);
      }
    } catch (caught) {
      if (mine === ticket) {
        error.set(errorMessage(caught));
      }
    }
  }

  function select(id: string | null): void {
    selectedId.set(id);
    if (id == null) {
      ticket += 1;
      detail.set(null);
      return;
    }
    void loadDetail(id);
  }

  function keepSelectionVisible(): void {
    const list = visible();
    if (list.length === 0) {
      select(null);
    } else if (!list.some((item) => item.id === selectedId())) {
      select(list[0]!.id);
    }
  }

  function setTab(next: TemplateTab): void {
    tab.set(next);
    keepSelectionVisible();
  }

  async function reload(focus?: string): Promise<void> {
    const client = getClient();
    if (client == null) {
      error.set("Daemon unreachable");
      return;
    }
    loading.set(true);
    error.set(null);
    try {
      templates.set(await listTemplates(client));
      if (focus != null) {
        tab.set("all");
        select(focus);
      } else {
        keepSelectionVisible();
      }
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      loading.set(false);
    }
  }

  async function remove(id: string): Promise<void> {
    const client = getClient();
    if (client == null) {
      return;
    }
    try {
      await removeTemplate(client, id);
      selectedId.set(null);
      await reload();
    } catch (caught) {
      error.set(errorMessage(caught));
    }
  }

  return { templates, tab, selectedId, detail, loading, error, visible, selected, setTab, select, reload, remove };
}
