import { useState } from "react";
import { invoke } from "../transport";
import { ExternalIcon, JiraIcon } from "../icons";
import { openLink } from "../util/links";
import { useDescription } from "../diff/useDescription";
import { IssueComments } from "../issues/IssueComments";
import { useCachedIssue } from "../issues/useCachedIssue";
import { type JiraIssue, reloadJiraLists } from "./jira";
import { JiraCommentBox } from "./JiraCommentBox";

type JiraPaneProps = {
  project: string;
  url: string;
  // Whether a ticket in a queue is linked to the issue, so it cannot be triaged again.
  hasTicket: boolean;
  // Starts a conversation in the project with `text`; false when it could not.
  onChat: (text: string) => Promise<boolean>;
};

// A Jira issue: its details, its comments and a box to add one. Shown from the saved copy while Jira answers.
export function JiraPane({ project, url, hasTicket, onChat }: JiraPaneProps) {
  const { issue, error: loadError, refresh } = useCachedIssue<JiraIssue>("saved_jira_issue", "jira_issue", { url });
  const [queued, setQueued] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const body = useDescription(issue?.body ?? "", "");

  if (!issue) return <p className="muted">{loadError ?? "Loading…"}</p>;
  const { text } = issue;

  async function triage() {
    setBusy(true);
    setError(null);
    try {
      await invoke("triage_jira_issue", { project, url });
      setQueued(true);
      reloadJiraLists();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }

  return (
    <div className="pane issue-view">
      <header className="diff-head">
        <h2>
          {issue.key} {issue.title}
        </h2>
        <div className="actions">
          <button className="open jira" onClick={() => openLink(issue.url, true)} aria-label="Open in Jira" title="Open in Jira">
            <JiraIcon />
            <ExternalIcon />
          </button>
          <button disabled={busy || !text} onClick={() => text && onChat(text)}>
            Chat
          </button>
          {!hasTicket && !queued && !issue.done && (
            <button className="primary" disabled={busy} onClick={triage}>
              {busy ? "Adding…" : "Triage"}
            </button>
          )}
        </div>
      </header>
      <div className="log" tabIndex={0} aria-label={`Issue ${issue.key}`}>
        {queued && <p className="muted">Added to the queue. Completing the ticket marks this issue done in Jira.</p>}
        {error && <p className="error">{error}</p>}
        {loadError && <p className="error">Showing the saved copy: {loadError}</p>}
        <JiraDetails issue={issue} />
        {body || <p className="muted">No description.</p>}
        {issue.comments ? <IssueComments comments={issue.comments} cwd="" /> : !loadError && <p className="muted">Loading comments…</p>}
        <JiraCommentBox project={project} url={url} onSent={refresh} />
      </div>
    </div>
  );
}

function JiraDetails({ issue }: { issue: JiraIssue }) {
  const details: [string, string | null][] = [
    ["Status", issue.status],
    ["Type", issue.type],
    ["Priority", issue.priority],
    ["Assignee", issue.assignee ?? "Unassigned"],
    ["Reporter", issue.reporter],
    ["Created", new Date(issue.created).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" })],
    ["Labels", issue.labels.join(", ")],
  ];
  return (
    <dl className="jira-details">
      {details.map(
        ([name, value]) =>
          value && (
            <div key={name}>
              <dt>{name}</dt>
              <dd>{value}</dd>
            </div>
          ),
      )}
    </dl>
  );
}
