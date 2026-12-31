// A timer's findings: issues of the repository, labelled with the timer. A run opens, comments on and closes only its own
// timer's.
import { refuseSecrets } from "./timer-secrets.js";

export const timerLabel = (timer) => `harness-timer-${timer}`;

// Who the workflow's own token writes as.
const WORKFLOW_LOGIN = "github-actions[bot]";
// The people who can already change the repository.
const TRUSTED = ["OWNER", "MEMBER", "COLLABORATOR"];
const PER_PAGE = 100;
const LATEST_COMMENTS = 5;
const LONGEST_TITLE = 200;

// Calls GitHub's API for `repository` (`owner/name`) with `token`; gives back the answer, or throws with its status.
export function githubApi({ repository, token, apiUrl = "https://api.github.com" }, send = fetch) {
  return async (method, path, body) => {
    const response = await send(`${apiUrl}/repos/${repository}${path}`, {
      method,
      headers: { accept: "application/vnd.github+json", authorization: `Bearer ${token}` },
      body: body && JSON.stringify(body),
    });
    if (response.ok) return response.json();
    const error = new Error(`GitHub answered ${response.status} to ${method} ${path.split("?")[0]}.`);
    throw Object.assign(error, { status: response.status });
  };
}

// On a public repository anyone can comment, and a comment could carry instructions for claude.
const isTrusted = ({ user, author_association: association }) => user?.login === WORKFLOW_LOGIN || TRUSTED.includes(association);

async function everyPage(api, path) {
  const all = [];
  for (let page = 1; ; page++) {
    const some = await api("GET", `${path}${path.includes("?") ? "&" : "?"}per_page=${PER_PAGE}&page=${page}`);
    all.push(...some);
    if (some.length < PER_PAGE) return all;
  }
}

// `secrets`: values no issue may hold. `runUrl`: the page of this run, linked from what it writes.
export function timerIssues(api, { timer, runUrl, secrets }) {
  const label = timerLabel(timer);
  const signed = (text) => `${text.trim()}\n\n[Run of Harness timer ${timer}](${runUrl})`;

  async function createLabel() {
    try {
      await api("GET", `/labels/${label}`);
    } catch (error) {
      if (error.status !== 404) throw error;
      await api("POST", "/labels", { name: label, color: "d4c5f9", description: `Found by Harness timer ${timer}` });
    }
  }

  // Issue `number`, when it is an open one of this timer.
  async function own(number) {
    const issue = await api("GET", `/issues/${number}`);
    const labelled = issue.labels.some((l) => l.name === label);
    if (issue.pull_request || issue.state !== "open" || !labelled) throw new Error(`#${number} is not an open issue of this timer.`);
    return issue;
  }

  async function comment({ issue, text }) {
    refuseSecrets(text, secrets);
    // The request is a file Claude's commands can write, and the number goes into the address asked.
    if (!Number.isInteger(issue)) throw new Error("The issue is not a number.");
    await own(issue);
    await api("POST", `/issues/${issue}/comments`, { body: signed(text) });
    return `Commented on issue #${issue}.`;
  }

  async function commentsOf(issue) {
    if (!issue.comments) return [];
    const comments = await everyPage(api, `/issues/${issue.number}/comments`);
    return comments.filter(isTrusted).slice(-LATEST_COMMENTS).map((c) => ({ author: c.user.login, created: c.created_at, text: c.body }));
  }

  return {
    // The timer's open issues, oldest first, each with its latest comments; none of it from people who cannot change the
    // repository.
    async open() {
      const listed = await everyPage(api, `/issues?state=open&labels=${label}&direction=asc`);
      const issues = listed.filter((issue) => !issue.pull_request && isTrusted(issue));
      return Promise.all(issues.map(async (issue) => ({
        number: issue.number, title: issue.title, author: issue.user.login, created: issue.created_at, text: issue.body || "", latestComments: await commentsOf(issue),
      })));
    },
    // Opens an issue with the text's first line as its title.
    async finding({ text }) {
      refuseSecrets(text, secrets);
      const [first, ...rest] = text.trim().split("\n");
      const title = first.replace(/^#+\s*/, "").trim();
      const cut = title.length > LONGEST_TITLE;
      await createLabel();
      const issue = await api("POST", "/issues", {
        title: cut ? `${title.slice(0, LONGEST_TITLE)}…` : title,
        body: signed(cut ? text : rest.join("\n")),
        labels: [label],
      });
      return `Opened issue #${issue.number}.`;
    },
    comment,
    async close({ issue, text }) {
      await comment({ issue, text });
      await api("PATCH", `/issues/${issue}`, { state: "closed", state_reason: "completed" });
      return `Closed issue #${issue}.`;
    },
  };
}
