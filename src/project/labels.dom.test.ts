import { expect, test } from "vitest";
import { waitingLabel } from "./labels";

const label = (questions: number, clarifyItems: number) => waitingLabel({ questions, clarifyItems, prs: 1, blocked: false });

test("the red count's label says which of its questions are items in the queue's Clarify", () => {
  expect([label(1, 0), label(1, 1), label(2, 2), label(3, 1)]).toEqual([
    "2 things waiting for you: 1 question, 1 pull request ready to merge",
    "2 things waiting for you: 1 question (it is in the queue's Clarify), 1 pull request ready to merge",
    "3 things waiting for you: 2 questions (all are in the queue's Clarify), 1 pull request ready to merge",
    "4 things waiting for you: 3 questions (1 in the queue's Clarify), 1 pull request ready to merge",
  ]);
});
