import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { ExternalIcon, GitHubIcon } from "../icons";
import { openLink } from "../util/links";
import { useDescription } from "../diff/useDescription";
import { dropIssue, type Issue } from "./issues";
import { IssueComments } from "./IssueComments";
import { RequestDialog } from "../diff/RequestDialog";

type IssuePaneProps = {
  project: string;
  cwd: string;
  number: number;
  // Starts a conversation in the project with `text`; false when it could not.
  onChat: (text: string) => Promise<boolean>;
};

// What happened to the issue from this pane: still open, added to the queue, or closed.
type Outcome = "open" | "queued" | "closed";

export function IssuePane({ project, cwd, number, onChat }: IssuePaneProps) {
  const [issue, setIssue] = useState<Issue | string | null>(null);
  const [outcome, setOutcome] = useState<Outcome>("open");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);

  useEffect(() => {
    let stopped = false;
    invoke<Issue>("issue_detail", { cwd, number }).then(
      (i) => !stopped && setIssue(i),
      (e) => !stopped && setIssue(String(e)),
    );
    return () => {
      stopped = true;
    };
  }, [cwd, number]);
  const body = useDescription(typeof issue === "object" && issue ? issue.body : "", cwd);

  if (issue === null) return <p className="muted">Loading…</p>;
  if (typeof issue === "string") return <p className="muted">{issue}</p>;

  async function triage(i: Issue) {
    setBusy(true);
    setError(null);
    try {
      await invoke("triage_issue", { project, cwd, number });
      dropIssue(i.url);
      setOutcome("queued");
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }

  return (
    <div className="pane issue-view">
      <header className="diff-head">
        <h2>
          #{issue.number} {issue.title}
        </h2>
        <div className="actions">
          <button className="open github" onClick={() => openLink(issue.url, true)} aria-label="Open on GitHub" title="Open on GitHub">
            <GitHubIcon />
            <ExternalIcon />
          </button>
          <button disabled={busy} onClick={() => onChat(issue.text)}>
            Chat
          </button>
          {outcome === "open" && (
            <>
              <button disabled={busy} onClick={() => setAsking(true)}>
                Won't fix
              </button>
              <button className="primary" disabled={busy} onClick={() => triage(issue)}>
                {busy ? "Adding…" : "Triage"}
              </button>
            </>
          )}
        </div>
      </header>
      <div className="log" tabIndex={0} aria-label={`Issue #${issue.number}`}>
        {outcome === "queued" && <p className="muted">Added to the queue; the issue is now labelled “in progress”.</p>}
        {outcome === "closed" && <p className="muted">Closed as not planned.</p>}
        {error && <p className="error">{error}</p>}
        {issue.labels.length > 0 && (
          <ul className="issue-labels" aria-label="Labels">
            {issue.labels.map((l) => (
              <li key={l}>{l}</li>
            ))}
          </ul>
        )}
        {body || <p className="muted">No description.</p>}
        <IssueComments comments={issue.comments} cwd={cwd} />
      </div>
      {asking && (
        <RequestDialog
          project={project}
          draft={`wontfix:${issue.url}`}
          label={`Why won't #${issue.number} be fixed?`}
          note="Posted as the closing comment; the issue closes as not planned."
          onSend={(reason) => invoke("wont_fix_issue", { cwd, number, reason })}
          onSent={() => (dropIssue(issue.url), setOutcome("closed"))}
          onClose={() => setAsking(false)}
        />
      )}
    </div>
  );
}
