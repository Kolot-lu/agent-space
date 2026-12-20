import { Clipboard, signal } from "nsh";
import { errorMessage, exportRules } from "../../api";
import type { RuleExportFile, RuleFileFormat } from "../../generated";
import type { ClipboardWrite, RulesTransferHost } from "./rules-import";
import { rulesSession } from "./rules-host";

export type RulesExportHost = RulesTransferHost;

/** Export sheet: format, rendered files and clipboard copy. */
export function createRulesExport(host: RulesExportHost) {
  const exportOpen = signal(false);
  const exportLoading = signal(false);
  const exportError = signal<string | null>(null);
  const exportFormat = signal<RuleFileFormat>("agents_md");
  const exportFiles = signal<readonly RuleExportFile[]>([]);
  const copiedPath = signal<string | null>(null);
  let exportGen = 0;

  function writeClipboard(): ClipboardWrite {
    return host.writeClipboard ?? ((text) => Clipboard.writeText(text));
  }

  async function openExport(): Promise<void> {
    exportOpen.set(true);
    exportError.set(null);
    copiedPath.set(null);
    await loadExport(exportFormat());
  }

  function closeExport(): void {
    exportOpen.set(false);
    exportGen += 1;
  }

  async function setExportFormat(format: RuleFileFormat): Promise<void> {
    exportFormat.set(format);
    copiedPath.set(null);
    await loadExport(format);
  }

  async function loadExport(format: RuleFileFormat): Promise<void> {
    const ready = rulesSession(host);
    if (ready == null) {
      exportError.set("Daemon unreachable");
      return;
    }
    const gen = (exportGen += 1);
    exportLoading.set(true);
    exportError.set(null);
    try {
      const files = await exportRules(ready.client, ready.projectId, format);
      if (!host.alive() || gen !== exportGen) {
        return;
      }
      exportFiles.set(files);
    } catch (caught) {
      if (host.alive() && gen === exportGen) {
        exportError.set(errorMessage(caught));
        exportFiles.set([]);
      }
    } finally {
      if (host.alive() && gen === exportGen) {
        exportLoading.set(false);
      }
    }
  }

  async function copyExport(path: string, content: string): Promise<void> {
    const result = await writeClipboard()(content);
    if (!host.alive()) {
      return;
    }
    if (result === "written" || result === "requested") {
      copiedPath.set(path);
      return;
    }
    exportError.set("Could not copy");
  }

  return {
    exportOpen,
    exportLoading,
    exportError,
    exportFormat,
    exportFiles,
    copiedPath,
    openExport,
    closeExport,
    setExportFormat,
    copyExport,
  };
}
