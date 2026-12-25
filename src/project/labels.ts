import { plural } from "../util";

export const waitingLabel = ({ questions, prs, blocked }: { questions: number; prs: number; blocked: boolean }) =>
  `${plural(questions + prs, "thing", "things")} waiting for you: ${[
    questions && plural(questions, "question", "questions"),
    prs && plural(prs, "pull request ready to merge", "pull requests ready to merge"),
  ]
    .filter(Boolean)
    .join(", ")}${blocked ? "; an agent has stopped until you act" : ""}`;

export const unreadLabel = (n: number) => `${plural(n, "thing", "things")} you have not opened`;
export const queueLabel = (n: number) => `${n} ${n === 1 ? "item is" : "items are"} waiting in the queue`;
