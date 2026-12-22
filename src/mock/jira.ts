// The Jira commands: busy-queue starts connected to acme.atlassian.net with the Jira project Web on Harness, which holds
// more open issues than one page; the other scenarios start with Jira not connected. Connecting answers at once, and
// refuses the token "wrong". Triage drops an issue from the list, and a comment shows on its issue. One issue belongs to
// the ticket dark-mode-toggle (scenarios.ts), so no list has it.
import type { JiraIssue, JiraProject } from "../jira/jira";
import type { JiraAccount } from "../jira/jiraAccount";

type Args = Record<string, unknown>;

const BROWSE = "https://acme.atlassian.net/browse";
const ME = "Sam Lee";
export const JIRA_ACCOUNT: JiraAccount = { site: "acme.atlassian.net", email: "sam@acme.example", name: ME };
export const JIRA_PROJECTS: JiraProject[] = [
  { code: "WEB", name: "Web" },
  { code: "OPS", name: "Operations" },
  { code: "MOB", name: "Mobile apps for customers and partners" },
];
export const DARK_MODE_ISSUE = `${BROWSE}/WEB-12`;

type FullIssue = JiraIssue & Required<Pick<JiraIssue, "comments" | "text">>;

const issue = (key: string, title: string, over: Partial<JiraIssue> = {}): FullIssue => {
  const url = `${BROWSE}/${key}`;
  const body = over.body ?? "";
  return { key, title, url, body, status: "To Do", done: false, type: "Task", priority: "Medium", assignee: ME, reporter: "Ann Ortiz", labels: [], created: "2026-11-24T09:30:00.000+0000", comments: [], text: `Jira issue ${key}: ${title}\n${url}\n\n${body}\n`, ...over };
};

export const JIRA_ISSUES: FullIssue[] = [
  issue("WEB-91", "Checkout button overlaps the total on narrow screens", {
    body: "On a phone the **Pay now** button covers the last line of the total.\n\n1. Open the basket on a phone\n2. Add three items\n3. Scroll to the foot",
    status: "In Progress",
    type: "Bug",
    priority: "High",
    labels: ["checkout", "mobile"],
    comments: [
      { author: "Ann Ortiz", body: "Two customers wrote in about this today. Both were on small phones, and both could still pay after turning the phone sideways.", url: `${BROWSE}/WEB-91?focusedCommentId=1`, created: "2026-11-25T10:00:00.000+0000" },
      { author: "Bo Chen", body: "The button has a fixed position since the last release.", url: `${BROWSE}/WEB-91?focusedCommentId=2`, created: "2026-11-26T08:15:00.000+0000" },
    ],
  }),
  issue("WEB-88", "Show the delivery date in the order confirmation"),
  issue("WEB-12", "Offer a dark theme", { body: "Customers ask for a dark theme in their account settings.", status: "In Progress", type: "Story" }),
  ...Array.from({ length: 60 }, (_, i) => issue(`WEB-${80 - i}`, `Update the help page for release ${60 - i}`, { assignee: i % 2 ? "Bo Chen" : null })).filter((i) => i.key !== "WEB-12"),
];

export function jiraAnswers(connected: boolean) {
  let account = connected ? JIRA_ACCOUNT : null;
  let added = connected ? [JIRA_PROJECTS[0]] : [];
  let issues = JIRA_ISSUES;
  const ticketed = new Set([DARK_MODE_ISSUE]);
  const find = (url: unknown) => issues.find((i) => i.url === url);
  return {
    jira_account: () => account,
    connect_jira: ({ site, email, token }: Args) => {
      if (token === "wrong") throw "Jira refused the email or API token.";
      return (account = { site: site as string, email: email as string, name: ME });
    },
    disconnect_jira: () => void (account = null),
    search_jira_projects: ({ search }: Args) => JIRA_PROJECTS.filter((p) => `${p.name} ${p.code}`.toLowerCase().includes((search as string).toLowerCase())),
    jira_projects: ({ project }: Args) => (project === "harness" ? added : []),
    add_jira_project: ({ code, name }: Args) => void (added = [...added, { code: code as string, name: name as string }]),
    remove_jira_project: ({ code }: Args) => void (added = added.filter((p) => p.code !== code)),
    jira_issues: ({ code, others, limit }: Args) => {
      const found = issues.filter((i) => i.key.startsWith(`${code}-`) && !ticketed.has(i.url) && (i.assignee !== ME) === others);
      return { issues: found.slice(0, limit as number).map(({ key, title, url }) => ({ key, title, url })), more: found.length > (limit as number) };
    },
    saved_jira_issue: ({ url }: Args) => find(url) ?? null,
    jira_issue: ({ url }: Args) => find(url) ?? Promise.reject("Jira has no such issue, or your account cannot see it."),
    comment_on_jira_issue: ({ url, body }: Args) => {
      issues = issues.map((i) => (i.url === url ? { ...i, comments: [...i.comments, { author: ME, body: body as string, url: `${i.url}?focusedCommentId=${i.comments.length + 1}`, created: "2026-12-01T12:00:00.000+0000" }] } : i));
    },
    triage_jira_issue: ({ url }: Args) => void ticketed.add(url as string),
  };
}
