import { Scroll, Text, View, cleanup, effect, signal, type ScrollRef } from "nsh";
import { cancelQuestion, type DaemonClient } from "../../api";
import type { Agent, PermissionRequest, QuestionDto, Task } from "../../generated";
import { Button, EmptyState, Panel } from "../../ui";
import { QuestionCard } from "../questions/question-card";
import { questionGroups } from "../questions/question-dialog-state";
import { PermissionBar } from "./permission-bar";
import type { AnswerPermissionFn } from "./types";

/** How often the waiting times are redrawn. */
const CLOCK_MS = 30_000;

export type NeedsYouInboxProps = {
  readonly requests: readonly PermissionRequest[];
  readonly agents: readonly Agent[];
  /** Questions for the user, the longest waiting first; dismissing them needs `client`. */
  readonly questions?: readonly QuestionDto[];
  readonly client?: DaemonClient;
  readonly tasks?: readonly Task[] | null;
  readonly highlightQuestionId?: string | null;
  /** Opens the answer dialog. */
  readonly onAnswerQuestion?: (questionId: string) => void;
  readonly answeringId?: string | null;
  readonly answerError?: string | null;
  readonly onAnswer?: AnswerPermissionFn;
  readonly onSelectAgent?: (agentId: string) => void;
  readonly testID?: string;
};

/**
 * Project-wide "Needs you" list: pending permission requests first, since an agent is
 * stopped on them, then open questions.
 */
export function NeedsYouInbox(props: NeedsYouInboxProps) {
  const questions = () => (props.client == null ? [] : (props.questions ?? []));
  const count = () => props.requests.length + questions().length;
  const agentName = (agentId: string): string =>
    props.agents.find((a) => a.id === agentId)?.name ?? agentId;
  const now = signal(Date.now());
  const clock = setInterval(() => now.set(Date.now()), CLOCK_MS);
  cleanup(() => clearInterval(clock));

  // The question a notification pointed at is brought into view once it is laid out.
  let scroller: ScrollRef | undefined;
  const tops = new Map<string, number>();
  let shown: string | null = null;
  function reveal(): void {
    const id = props.highlightQuestionId;
    const top = id == null ? undefined : tops.get(id);
    if (id == null || top == null || id === shown) {
      return;
    }
    shown = id;
    scroller?.scrollTo({ y: top, animated: false });
  }
  effect(reveal);

  return (
    <View
      testID={props.testID ?? "needs-you-inbox"}
      class="flex-1 min-h-0 flex flex-col gap-2"
    >
      <Text
        testID="needs-you-title"
        class="text-[11px] font-semibold uppercase tracking-wider text-fg-3 flex-none"
      >
        {`Needs you · ${count()}`}
      </Text>
      <If when={count() === 0}>
        <EmptyState
          testID="needs-you-empty"
          title="All clear"
          description="Nothing is waiting for you."
          class="py-4"
        />
      </If>
      <If when={count() > 0}>
        <Scroll
          ref={(ref: ScrollRef) => {
            scroller = ref;
          }}
          testID="needs-you-list"
          class="flex-1 min-h-0"
          contentClass="gap-2 pb-2"
        >
          <Each
            of={props.requests}
            key={(r: PermissionRequest) => r.id}
          >
            {(request) => {
              const req = request();
              const forAgent = () =>
                props.requests.filter((r) => r.agent_id === req.agent_id);
              return (
                <Panel testID={`needs-you-item-${req.id}`} class="p-2 gap-2">
                  <PermissionBar
                    request={req}
                    agentName={agentName(req.agent_id)}
                    position={forAgent().findIndex((r) => r.id === req.id) + 1}
                    total={forAgent().length}
                    answering={props.answeringId === req.id}
                    error={
                      props.answeringId === req.id ? props.answerError : null
                    }
                    onAnswer={(optionId) => props.onAnswer?.(req, optionId)}
                  />
                  <If when={props.onSelectAgent != null}>
                    <Button
                      label={`Open ${agentName(req.agent_id)}`}
                      size="sm"
                      variant="ghost"
                      testID={`needs-you-open-${req.id}`}
                      onPress={() => props.onSelectAgent?.(req.agent_id)}
                    />
                  </If>
                </Panel>
              );
            }}
          </Each>
          <Each
            of={questionGroups(questions())}
            key={(group: QuestionDto[]) => group[0]!.group ?? group[0]!.id}
          >
            {(group) => (
              <View
                onLayout={(event) => {
                  for (const question of group()) {
                    tops.set(question.id, event.bounds.origin.y);
                  }
                  reveal();
                }}
              >
                <QuestionCard
                  questions={group()}
                  agents={props.agents}
                  tasks={props.tasks}
                  nowMs={now()}
                  highlighted={group().some((q) => q.id === props.highlightQuestionId)}
                  onAnswer={() => props.onAnswerQuestion?.(group()[0]!.id)}
                  onDismiss={(questionId) => cancelQuestion(props.client!, questionId)}
                />
              </View>
            )}
          </Each>
        </Scroll>
      </If>
    </View>
  );
}
