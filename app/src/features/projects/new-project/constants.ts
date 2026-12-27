/** Max length for the optional project description. */
export const DESCRIPTION_MAX = 140;

/** Shared by both prompts: roles are of no use without their repository access. */
const SETUP_ACCESS =
  " Give every role access to each repository with propose_settings_change (set_repo_access items), and work through the onboarding note in full.";

/**
 * Setup prompt when the coordinator may edit identity: set description and icon
 * immediately, create proposed roles with set_role_model, then reply with a first plan.
 */
export const COORDINATOR_SETUP_MESSAGE_EDIT =
  "Set up this project: read the folder, then set a description and an icon with update_project (the user can undo). Create the roles you propose with set_role_model on the project's worker model (from get_model_settings) unless there is a clear reason for another, then reply with a first plan." +
  SETUP_ACCESS;

/**
 * Setup prompt when the coordinator must not edit identity: propose and ask first.
 */
export const COORDINATOR_SETUP_MESSAGE_ASK =
  "Set up this project: read the folder, then propose a description, an icon, roles and a first plan. Ask before each change." +
  SETUP_ACCESS;

/** Chooses the create-time coordinator setup prompt from the identity-edit flag. */
export function coordinatorSetupMessage(canEditIdentity: boolean): string {
  return canEditIdentity
    ? COORDINATOR_SETUP_MESSAGE_EDIT
    : COORDINATOR_SETUP_MESSAGE_ASK;
}

export const FOLDER_PICK_TITLE = "Open project";
