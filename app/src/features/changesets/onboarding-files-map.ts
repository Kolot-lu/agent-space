import type {
  OnboardingEnvSkipReasonDto,
  OnboardingFindingsDto,
  OnboardingIconFormatDto,
} from "../../generated";

/** One `.env` file of the onboarding summary. Key names only, never values. */
export type EnvFileView = {
  readonly id: string;
  readonly path: string;
  readonly env: string;
  readonly keys: readonly string[];
  readonly offered: boolean;
  /** "Offered for import" or "Not offered · <reason>", plus empty keys left out. */
  readonly status: string;
};

/** One logo/icon candidate of the onboarding summary. */
export type IconFileView = {
  readonly id: string;
  readonly path: string;
  readonly format: string;
  readonly usable: boolean;
  readonly status: string;
};

const SKIP_REASON: Record<OnboardingEnvSkipReasonDto, string> = {
  example: "example file",
  no_keys: "no keys",
  invalid_keys: "invalid key names",
  invalid_env: "invalid environment name",
  already_imported: "already imported",
  empty_values: "every value is empty",
};

const FORMAT_LABEL: Record<OnboardingIconFormatDto, string> = {
  png: "PNG",
  jpeg: "JPEG",
  svg: "SVG",
  ico: "ICO",
};

/** Every `.env` file across repos, offered ones first. */
export function envFileViews(findings: OnboardingFindingsDto | null): readonly EnvFileView[] {
  if (findings == null) {
    return [];
  }
  const views = findings.repos.flatMap((repo) =>
    repo.env_files.map((file) => ({
      id: `${repo.repo}:${file.path}`,
      path: file.path,
      env: file.env,
      keys: file.keys,
      offered: file.offered,
      status:
        (file.offered
          ? "Offered for import"
          : `Not offered · ${file.skip_reason != null ? SKIP_REASON[file.skip_reason] : "skipped"}`) +
        emptyKeysNote(file.empty_keys.length, file.offered),
    })),
  );
  return [...views.filter((v) => v.offered), ...views.filter((v) => !v.offered)];
}

/** ` · 2 empty keys skipped`, or nothing when the file has none or none were offered anyway. */
function emptyKeysNote(count: number, offered: boolean): string {
  if (count === 0 || !offered) {
    return "";
  }
  return count === 1 ? " · 1 empty key skipped" : ` · ${count} empty keys skipped`;
}

/** Every icon candidate across repos, in the daemon's best-first order. */
export function iconFileViews(findings: OnboardingFindingsDto | null): readonly IconFileView[] {
  if (findings == null) {
    return [];
  }
  return findings.repos.flatMap((repo) =>
    repo.icons.map((icon) => ({
      id: `${repo.repo}:${icon.path}`,
      path: icon.path,
      format: FORMAT_LABEL[icon.format],
      usable: icon.usable,
      status: icon.usable ? "Usable as project icon" : "Found · cannot be used (PNG or JPEG only)",
    })),
  );
}
