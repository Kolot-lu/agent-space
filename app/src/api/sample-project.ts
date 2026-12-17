import type { Project } from "../generated";

export const SAMPLE_PROJECT_ID = "11111111-1111-4111-8111-111111111111";

/**
 * Minimal {@link Project} for UI unit tests; override fields as needed.
 */
export function sampleProject(overrides: Partial<Project> = {}): Project {
  return {
    id: SAMPLE_PROJECT_ID,
    name: "shop-api",
    created_at: 1,
    root: "/tmp/shop-api",
    icon: { kind: "monogram" },
    isolation: "in_place",
    coordinator_can_edit_identity: true,
    repos: [],
    ...overrides,
  };
}
