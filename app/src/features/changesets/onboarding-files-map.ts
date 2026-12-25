import type { OnboardingFindingsDto, OnboardingIconFormatDto } from "../../generated";

/** One `.env` file of the onboarding summary: listed by name, never read. */
export type EnvFileView = {
  readonly id: string;
  readonly path: string;
  readonly env: string;
  readonly example: boolean;
  /** "Your file · agents never read it", or "Template" for `.env.example` and the like. */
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

const FORMAT_LABEL: Record<OnboardingIconFormatDto, string> = {
  png: "PNG",
  jpeg: "JPEG",
  svg: "SVG",
  ico: "ICO",
};

/** Every `.env` file across repos, the user's own files first. */
export function envFileViews(findings: OnboardingFindingsDto | null): readonly EnvFileView[] {
  if (findings == null) {
    return [];
  }
  const views = findings.repos.flatMap((repo) =>
    repo.env_files.map((file) => ({
      id: `${repo.repo}:${file.path}`,
      path: file.path,
      env: file.env,
      example: file.example,
      status: file.example ? "Template" : "Your file · agents never read it",
    })),
  );
  return [...views.filter((v) => !v.example), ...views.filter((v) => v.example)];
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
