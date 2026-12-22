// The Jira commands: busy-queue starts connected to acme.atlassian.net with the Jira project Web on Harness, which holds
// more open issues than one page, and Mobile apps, whose issues are filtered; the other scenarios start with Jira not connected. Connecting answers at once, and
// refuses the token "wrong". Triage drops an issue from the list, and a comment shows on its issue. One issue belongs to
// the ticket dark-mode-toggle (scenarios.ts), so no list has it. The mock does not apply a JQL query, but refuses one with
// unbalanced parentheses or an ORDER BY.
import type { Epic } from "../jira/EpicSelect";
import { type FilteredJiraProject, type IssueFilters, NO_FILTERS } from "../jira/issueFilters";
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
  { code: "PAY", name: "Payments" },
];
const ADDED_AT_START: FilteredJiraProject[] = [
  { ...JIRA_PROJECTS[0], filters: NO_FILTERS },
  { ...JIRA_PROJECTS[2], filters: { epic_key: "MOB-9", epic_title: "Fewer steps to sign in", search_term: "", label: "release", jql: "priority >= Medium" } },
];
// The epics of each Jira project, with the keys of their issues.
const EPICS: Record<string, (Epic & { issues: string[] })[]> = {
  WEB: [
    { key: "WEB-90", title: "A checkout that works on every phone", issues: ["WEB-91"] },
    { key: "WEB-13", title: "Help pages people can find", issues: ["WEB-80", "WEB-79"] },
  ],
  MOB: [{ key: "MOB-9", title: "Fewer steps to sign in", issues: ["MOB-31", "MOB-30"] }],
};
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
  issue("MOB-31", "Keep people signed in after an update", { labels: ["release"] }),
  issue("MOB-30", "Sign in with a fingerprint", { assignee: "Bo Chen", labels: ["release"] }),
  issue("MOB-24", "Show the app's version in its settings"),
];

function checkJql(jql: string) {
  if (jql.split("(").length !== jql.split(")").length) throw "Jira answered: Error in the JQL Query: Expecting ')' before the end of the query.";
  if (/\border\s+by\b/i.test(jql)) throw "Take ORDER BY out of the JQL query: the newest issues are always listed first.";
}

function matches({ key, title, body, labels }: FullIssue, { epic_key, search_term, label }: IssueFilters) {
  const inEpic = Object.values(EPICS).flat().some((epic) => epic.key === epic_key && epic.issues.includes(key));
  return (!epic_key || inEpic) && `${title} ${body}`.toLowerCase().includes(search_term.toLowerCase()) && (!label || labels.includes(label));
}

export function jiraAnswers(connected: boolean) {
  let account = connected ? JIRA_ACCOUNT : null;
  let added = connected ? ADDED_AT_START : [];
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
    jira_epics: ({ code }: Args) => (EPICS[code as string] ?? []).map(({ key, title }) => ({ key, title })),
    add_jira_project: ({ code, name, filters }: Args) => {
      checkJql((filters as IssueFilters).jql);
      added = [...added, { code: code as string, name: name as string, filters: filters as IssueFilters }];
    },
    set_jira_project_filters: ({ code, filters }: Args) => {
      checkJql((filters as IssueFilters).jql);
      added = added.map((p) => (p.code === code ? { ...p, filters: filters as IssueFilters } : p));
    },
    remove_jira_project: ({ code }: Args) => void (added = added.filter((p) => p.code !== code)),
    jira_issues: ({ code, others, filters, limit }: Args) => {
      const found = issues.filter((i) => i.key.startsWith(`${code}-`) && !ticketed.has(i.url) && (i.assignee !== ME) === others && matches(i, filters as IssueFilters));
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
