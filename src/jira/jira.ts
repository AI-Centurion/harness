// The Jira projects and issues the sidebar and the Jira issue pane show (commands/jira.rs, commands/jira/issues.rs).
export type JiraProject = { code: string; name: string };
export type JiraIssueRow = { key: string; title: string; url: string };
// `more`: Jira holds more issues than the ones asked for.
export type JiraIssueList = { issues: JiraIssueRow[]; more: boolean };
export type JiraComment = { author: string; body: string; url: string; created: string };
// `text`: the issue as one block, for a conversation. A copy saved by the sidebar's list has neither `comments` nor `text`.
export type JiraIssue = JiraIssueRow & {
  body: string;
  status: string;
  done: boolean;
  type: string | null;
  priority: string | null;
  assignee: string | null;
  reporter: string | null;
  labels: string[];
  created: string;
  comments?: JiraComment[];
  text?: string;
};

// Bumped when a ticket takes or gives back an issue, so the sidebar's lists are fetched again at once.
let listsVersion = 0;
const listeners = new Set<() => void>();
export const jiraListsVersion = () => listsVersion;
export function subscribeJiraLists(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}
export function reloadJiraLists() {
  listsVersion++;
  listeners.forEach((listener) => listener());
}
