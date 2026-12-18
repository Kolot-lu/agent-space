import type { FolderScan, Project } from "../../../generated";
import type { ScanKind } from "../new-project/scan-kind";

export type SheetPhase =
  | { readonly kind: "choose" }
  | { readonly kind: "loading"; readonly path: string }
  | { readonly kind: "error"; readonly path: string; readonly message: string }
  | {
      readonly kind: "ready";
      readonly path: string;
      readonly scan: FolderScan;
      readonly scanKind: ScanKind;
    }
  | {
      readonly kind: "duplicate";
      readonly path: string;
      readonly project: Project;
    };
