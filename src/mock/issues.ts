// The GitHub issue commands: in busy-queue the harness folder is a checkout of me/harness, with two issues labelled
// `triage`; the other scenarios' folders are not on GitHub. Triage and Won't fix drop the issue from the list.
import type { Issue } from "../issues/issues";

export const ISSUE_REPO = "me/harness";
const URL = `https://github.com/${ISSUE_REPO}/issues`;

const issue = (over: Partial<Issue> & Pick<Issue, "number" | "title">): Issue => {
  const i = { url: `${URL}/${over.number}`, body: "", labels: ["triage"], comments: [], ...over };
  return { ...i, text: `GitHub issue #${i.number}: ${i.title}\n${i.url}\nLabels: ${i.labels.join(", ")}\n\n${i.body}\n` };
};

export const ISSUES: Issue[] = [
  issue({
    number: 57,
    title: "Sidebar flickers when a pull request merges",
    body: "When a pull request merges, the **Pull requests** group empties for a moment and fills again.\n\n1. Open a project with an open pull request\n2. Merge it on GitHub\n3. Watch the sidebar",
    labels: ["triage", "bug"],
    comments: [
      { author: "ann", body: "Seen this too on the phone. It happens every time the list refreshes after a merge, not just the first one, and the counts jump as well.", url: `${URL}/57#issuecomment-1001` },
      { author: "bo", body: "Could be the cache being cleared before the new list arrives.", url: `${URL}/57#issuecomment-1002` },
    ],
  }),
  issue({ number: 61, title: "Show the queue's waiting time per project", body: "A number next to each project saying how long its oldest item has waited.", labels: ["triage", "enhancement"] }),
];

export function issueAnswers(busy: boolean, githubFolder: string) {
  let open = busy ? ISSUES : [];
  const drop = (n: unknown) => void (open = open.filter((i) => i.number !== n));
  const find = (n: unknown) => ISSUES.find((i) => i.number === n) ?? Promise.reject(`Could not find issue #${n}.`);
  return {
    folder_repos: (a: Record<string, unknown>) => (a.paths as string[]).map((p) => (busy && p === githubFolder ? ISSUE_REPO : null)),
    list_issues: () => open.map(({ number, title, url }) => ({ number, title, url })),
    issue_detail: (a: Record<string, unknown>) => find(a.number),
    triage_issue: (a: Record<string, unknown>) => drop(a.number),
    wont_fix_issue: (a: Record<string, unknown>) => (String(a.reason ?? "").trim() ? drop(a.number) : Promise.reject("Write why it won't be fixed.")),
  };
}
