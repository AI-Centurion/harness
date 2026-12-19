// The GitHub issues labelled `triage` that the sidebar lists (issues.rs `triage_issues`, `issue_detail`).
export type IssueRow = { number: number; title: string; url: string };
export type IssueComment = { author: string; body: string; url: string };
// `text`: the issue as one block (title, URL, labels, body, comments), for a conversation or a queue task.
export type Issue = IssueRow & { body: string; labels: string[]; comments: IssueComment[]; text: string };

// Issues triaged or closed from the issue pane, by URL: their rows go at once, before GitHub's list catches up.
const handled = new Set<string>();
const listeners = new Set<() => void>();
let version = 0;

export function dropIssue(url: string) {
  handled.add(url);
  version++;
  listeners.forEach((l) => l());
}
export const isDropped = (url: string) => handled.has(url);
export const droppedVersion = () => version;
export function subscribeDropped(l: () => void) {
  listeners.add(l);
  return () => listeners.delete(l);
}
