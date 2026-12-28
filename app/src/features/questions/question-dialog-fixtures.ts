import type { QuestionDto } from "../../generated";

export type DialogCase = "single" | "several";

export const FIRST_ID = "ffffffff-ffff-4fff-8fff-fffffffffff1";
export const LONG_LABEL =
  "Оставить цены с НДС в корзине и на странице оплаты, а отдельную строку НДС показывать только в счёте (recommended by finance)";
export const UNBROKEN = "checkout_prices_including_value_added_tax_".repeat(5);

function question(position: number, over: Partial<QuestionDto>): QuestionDto {
  return {
    id: `ffffffff-ffff-4fff-8fff-fffffffffff${position + 1}`,
    project: "11111111-1111-4111-8111-111111111111",
    task: null,
    asker: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    text: "Should checkout show prices including VAT?",
    context: null,
    blocking: true,
    status: "escalated",
    answer: null,
    inbox_message: null,
    escalate_note: null,
    position,
    created_at: 1,
    updated_at: 1,
    answered_at: null,
    escalated_at: 1,
    ...over,
  };
}

const SINGLE = question(0, {
  context: [
    "**Today** the cart shows net prices.",
    "",
    "- the invoice has a VAT line",
    `- the flag is \`${UNBROKEN}\``,
  ].join("\n"),
  options: [
    { label: LONG_LABEL, description: UNBROKEN, recommended: true },
    { label: "Net prices", recommended: false },
  ],
});

const GROUP = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee1";

export function dialogQuestions(which: DialogCase): QuestionDto[] {
  if (which === "single") {
    return [SINGLE];
  }
  return [
    question(0, {
      group: GROUP,
      text: "Which database?",
      options: [
        { label: "Postgres", recommended: true },
        { label: "SQLite", recommended: false },
      ],
    }),
    question(1, {
      group: GROUP,
      text: "Which checks run before a merge?",
      multiple: true,
      options: [
        { label: "Tests", recommended: false },
        { label: "Lint", recommended: false },
        { label: "Build", recommended: false },
      ],
    }),
    question(2, { group: GROUP, text: "What should the release be called?" }),
  ];
}
