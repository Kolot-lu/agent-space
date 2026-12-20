import { signal } from "nsh";
import {
  errorMessage,
  importRules,
  listRuleImportSources,
  previewRuleImport,
} from "../../api";
import type {
  RuleFileFormat,
  RuleImportCandidate,
  RuleImportSource,
} from "../../generated";
import {
  candidateKey,
  defaultSelectedKeys,
  formatsInSources,
  importedToast,
  inputFromCandidate,
  sourcesOfFormat,
} from "./rules-import-copy";
import { createRulesExport } from "./rules-export";
import { rulesSession, type RulesDaemonHost } from "./rules-host";

export type ClipboardWrite = (
  text: string,
) => Promise<"written" | "failed" | "requested">;

export type RulesTransferHost = RulesDaemonHost & {
  readonly alive: () => boolean;
  readonly writeClipboard?: ClipboardWrite;
};

/** Import sheet, export sheet and the imported-rules toast. */
export function createRulesTransfer(host: RulesTransferHost) {
  const importOpen = signal(false);
  const importLoading = signal(false);
  const importError = signal<string | null>(null);
  const importSources = signal<readonly RuleImportSource[]>([]);
  const importFormat = signal<RuleFileFormat>("agents_md");
  const importPath = signal("");
  const importCandidates = signal<readonly RuleImportCandidate[]>([]);
  const importSelected = signal<ReadonlySet<string>>(new Set());
  const importExpanded = signal<ReadonlySet<string>>(new Set());
  const toast = signal<string | null>(null);
  const transferBusy = signal(false);
  let importGen = 0;

  const exporter = createRulesExport(host);

  async function openImport(): Promise<void> {
    importOpen.set(true);
    importError.set(null);
    importCandidates.set([]);
    importSelected.set(new Set());
    importExpanded.set(new Set());
    await loadSources();
  }

  function closeImport(): void {
    importOpen.set(false);
    importGen += 1;
  }

  async function loadSources(): Promise<void> {
    const ready = rulesSession(host);
    if (ready == null) {
      importError.set("Daemon unreachable");
      return;
    }
    const gen = (importGen += 1);
    importLoading.set(true);
    try {
      const sources = await listRuleImportSources(
        ready.client,
        ready.projectId,
      );
      if (!host.alive() || gen !== importGen) {
        return;
      }
      importSources.set(sources);
      const formats = formatsInSources(sources);
      if (formats.length === 0) {
        importPath.set("");
        importCandidates.set([]);
        return;
      }
      const format = formats.includes(importFormat())
        ? importFormat()
        : formats[0];
      importFormat.set(format);
      const first = sourcesOfFormat(sources, format)[0];
      if (first != null) {
        await loadPreview(first.path, gen);
      }
    } catch (caught) {
      if (host.alive() && gen === importGen) {
        importError.set(errorMessage(caught));
      }
    } finally {
      if (host.alive() && gen === importGen) {
        importLoading.set(false);
      }
    }
  }

  async function loadPreview(path: string, gen: number): Promise<void> {
    const ready = rulesSession(host);
    if (ready == null) {
      return;
    }
    importPath.set(path);
    importError.set(null);
    try {
      const preview = await previewRuleImport(
        ready.client,
        ready.projectId,
        path,
      );
      if (!host.alive() || gen !== importGen) {
        return;
      }
      importCandidates.set(preview.candidates);
      importSelected.set(defaultSelectedKeys(path, preview.candidates));
      importExpanded.set(new Set());
    } catch (caught) {
      if (host.alive() && gen === importGen) {
        importError.set(errorMessage(caught));
        importCandidates.set([]);
      }
    }
  }

  async function setImportFormat(format: RuleFileFormat): Promise<void> {
    importFormat.set(format);
    const first = sourcesOfFormat(importSources(), format)[0];
    if (first == null) {
      return;
    }
    const gen = (importGen += 1);
    importLoading.set(true);
    await loadPreview(first.path, gen);
    if (host.alive() && gen === importGen) {
      importLoading.set(false);
    }
  }

  async function setImportPath(path: string): Promise<void> {
    const gen = (importGen += 1);
    importLoading.set(true);
    await loadPreview(path, gen);
    if (host.alive() && gen === importGen) {
      importLoading.set(false);
    }
  }

  function toggleImport(key: string): void {
    const next = new Set(importSelected());
    if (next.has(key)) {
      next.delete(key);
    } else {
      next.add(key);
    }
    importSelected.set(next);
  }

  function selectAllImport(): void {
    const path = importPath();
    const keys = importCandidates().map((candidate, index) =>
      candidateKey(path, candidate, index),
    );
    importSelected.set(new Set(keys));
  }

  function selectNoneImport(): void {
    importSelected.set(new Set());
  }

  function toggleExpand(key: string): void {
    const next = new Set(importExpanded());
    if (next.has(key)) {
      next.delete(key);
    } else {
      next.add(key);
    }
    importExpanded.set(next);
  }

  async function submitImport(): Promise<void> {
    const ready = rulesSession(host);
    if (ready == null) {
      return;
    }
    const path = importPath();
    const selected = importSelected();
    const rules = importCandidates()
      .map((candidate, index) => ({ candidate, index }))
      .filter(({ candidate, index }) =>
        selected.has(candidateKey(path, candidate, index)),
      )
      .map(({ candidate }) => inputFromCandidate(path, candidate));
    if (rules.length === 0) {
      return;
    }
    transferBusy.set(true);
    importError.set(null);
    try {
      await importRules(ready.client, ready.projectId, rules);
      if (!host.alive()) {
        return;
      }
      closeImport();
      toast.set(importedToast(rules.length));
    } catch (caught) {
      if (host.alive()) {
        importError.set(errorMessage(caught));
      }
    } finally {
      if (host.alive()) {
        transferBusy.set(false);
      }
    }
  }

  return {
    importOpen,
    importLoading,
    importError,
    importSources,
    importFormat,
    importPath,
    importCandidates,
    importSelected,
    importExpanded,
    toast,
    transferBusy,
    hideToast: () => toast.set(null),
    openImport,
    closeImport,
    setImportFormat,
    setImportPath,
    toggleImport,
    selectAllImport,
    selectNoneImport,
    toggleExpand,
    submitImport,
    ...exporter,
  };
}
