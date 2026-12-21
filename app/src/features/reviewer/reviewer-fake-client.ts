import type {
  AutonomyPolicy,
  AutonomyState,
  Command,
  ModelChoice,
  ReviewerPolicyDto,
  TaskReviewRecordDto,
} from "../../generated";
import { createToolingFake, type FakeReply, type ToolingFake } from "../tooling/tooling-fake";
import {
  REVIEWER_MODELS,
  REVIEWER_POLICY_ON,
  REVIEWER_PROJECT,
  REVIEWER_PROVIDERS,
  REVIEWER_TASK,
  REVIEWER_TASK_REVIEW,
} from "./reviewer-fixtures";

const AUTONOMY_POLICY: AutonomyPolicy = {
  mode: "manual",
  max_consecutive_failures: 3,
  budget: {},
};
const AUTONOMY_RUNNING: AutonomyState = { kind: "running", since: 1_700_000_100_000 };

export type ReviewerFakeOptions = {
  readonly policy?: ReviewerPolicyDto;
  readonly reviews?: readonly TaskReviewRecordDto[];
  readonly saveError?: string;
  readonly loadError?: string;
  readonly withSettings?: boolean;
  readonly withReview?: boolean;
};

export type ReviewerFake = ToolingFake & {
  readonly setReviews: (next: readonly TaskReviewRecordDto[]) => void;
};

/** In-memory daemon for reviewer card, block and screenshot harnesses. */
export function createReviewerFake(options: ReviewerFakeOptions = {}): ReviewerFake {
  let policy: ReviewerPolicyDto = options.policy ?? REVIEWER_POLICY_ON;
  let reviews: TaskReviewRecordDto[] = [...(options.reviews ?? [])];
  const fake = createToolingFake("reviewer-harness", (command) =>
    answer(command, options, () => policy, (next) => {
      policy = next;
    }, () => reviews),
  );
  return {
    ...fake,
    setReviews: (next) => {
      reviews = [...next];
    },
  };
}

function answer(
  command: Command,
  options: ReviewerFakeOptions,
  policy: () => ReviewerPolicyDto,
  setPolicy: (next: ReviewerPolicyDto) => void,
  reviews: () => readonly TaskReviewRecordDto[],
): FakeReply {
  if (command.type === "get_reviewer_policy") {
    if (options.loadError != null) {
      return { fail: options.loadError };
    }
    return { type: "reviewer_policy", policy: policy() };
  }
  if (command.type === "set_reviewer_policy") {
    if (options.saveError != null) {
      return { fail: options.saveError };
    }
    setPolicy(savedPolicy(command.enabled, command.choice));
    return { type: "done" };
  }
  if (command.type === "list_task_reviews") {
    if (options.loadError != null) {
      return { fail: options.loadError };
    }
    return { type: "task_reviews", reviews: [...reviews()] };
  }
  if (command.type === "list_providers") {
    return { type: "providers", providers: [...REVIEWER_PROVIDERS] };
  }
  if (command.type === "list_models") {
    return {
      type: "models",
      provider: command.provider,
      models: [...(REVIEWER_MODELS[command.provider] ?? [])],
      source: "fallback",
    };
  }
  return answerHost(command, options);
}

function savedPolicy(enabled: boolean, choice: ModelChoice | undefined): ReviewerPolicyDto {
  return choice == null ? { enabled } : { enabled, choice };
}

function answerHost(command: Command, options: ReviewerFakeOptions): FakeReply {
  if (options.withSettings === true) {
    if (command.type === "get_autonomy") {
      return {
        type: "autonomy",
        policy: AUTONOMY_POLICY,
        state: AUTONOMY_RUNNING,
        tokens_used: 0,
        minutes_used: 0,
      };
    }
  }
  if (options.withReview === true) {
    if (command.type === "get_task_review") {
      return { type: "task_review", review: REVIEWER_TASK_REVIEW };
    }
    if (command.type === "list_agents") {
      return { type: "agents", agents: [] };
    }
    if (command.type === "list_tasks") {
      return { type: "tasks", tasks: [REVIEWER_TASK] };
    }
    if (command.type === "get_overlaps") {
      return { type: "overlaps", overlaps: [] };
    }
  }
  if (command.type === "list_changesets") {
    return { type: "changesets", changesets: [] };
  }
  return { type: "done" };
}

export { REVIEWER_PROJECT, REVIEWER_TASK };
