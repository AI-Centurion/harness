import { plural } from "../util";

// What waits on the user in a project, as the red count beside its name counts it: `clarifyItems` of the `questions`
// are items in Clarify, whose dot shows only in the queue pane.
export type WaitingCounts = { questions: number; clarifyItems: number; prs: number; blocked: boolean };

// How many of the questions are items in Clarify, whose dot is in the queue pane, not on a row under the project.
function describeClarifyItems(questions: number, clarifyItems: number) {
  if (!clarifyItems) return "";
  if (clarifyItems < questions) return ` (${clarifyItems} in the queue's Clarify)`;
  return questions === 1 ? " (it is in the queue's Clarify)" : " (all are in the queue's Clarify)";
}

const describeQuestions = (questions: number, clarifyItems: number) => plural(questions, "question", "questions") + describeClarifyItems(questions, clarifyItems);

export const waitingLabel = ({ questions, clarifyItems, prs, blocked }: WaitingCounts) =>
  `${plural(questions + prs, "thing", "things")} waiting for you: ${[
    questions && describeQuestions(questions, clarifyItems),
    prs && plural(prs, "pull request ready to merge", "pull requests ready to merge"),
  ]
    .filter(Boolean)
    .join(", ")}${blocked ? "; an agent has stopped until you act" : ""}`;

export const unreadLabel = (n: number) => `${plural(n, "thing", "things")} you have not opened`;
export const queueLabel = (n: number) => `${n} ${n === 1 ? "item is" : "items are"} waiting in the queue`;
