import { openLink } from "../about/links";
import { type GitHubTimerResults, resultsSummary, resultsWarning, useGitHubTimerResults } from "./githubResults";
import { shortTime, type Timer } from "./timers";

// What the timer did on GitHub, read there: its open findings and its last runs, each a link, and a warning when GitHub
// no longer fires it or its results cannot be read.
export function GitHubTimerResultsList({ timer }: { timer: Timer }) {
  const results = useGitHubTimerResults(timer.project, true);
  const own = Array.isArray(results) ? results.find((r) => r.timer === timer.id) : undefined;
  const workflow = `https://github.com/${timer.repository}/actions/workflows/claude-timers.yml`;
  return (
    <>
      <h3>Results</h3>
      {results === null && <p className="muted">Loading results…</p>}
      {typeof results === "string" && <p className="error">{results}</p>}
      {own && <Results results={own} />}
      <a href={workflow} onClick={openLink}>
        {own?.workflow_state?.startsWith("disabled") ? "Switch the timers on again on GitHub" : "All runs on GitHub"}
      </a>
    </>
  );
}

function Results({ results: r }: { results: GitHubTimerResults }) {
  const warning = resultsWarning(r);
  if (r.error) return <p className="error">{`${warning}: ${r.error}`}</p>;
  return (
    <>
      {warning && <p className="error">{r.workflow_state === "disabled_inactivity" ? "GitHub switched this repository's timers off, after 60 days without a commit." : `${warning}.`}</p>}
      <p>{resultsSummary(r, " in the last 7 days")}</p>
      <ul className="timer-results">
        {r.findings.map((f) => (
          <li key={f.number}>
            <a href={f.url} onClick={openLink}>
              #{f.number} {f.title}
            </a>
          </li>
        ))}
      </ul>
      {r.runs.length > 0 && (
        <>
          <h3>Last runs</h3>
          <ul className="timer-results">
            {r.runs.map((run) => (
              <li key={run.url}>
                <a href={run.url} onClick={openLink}>
                  {shortTime(run.started)}
                </a>{" "}
                <span className={run.conclusion === "failure" ? "error" : "muted"}>{conclusionWords(run.conclusion)}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  );
}

// GitHub's conclusion in plain words, such as "timed out".
function conclusionWords(conclusion: string | null) {
  switch (conclusion) {
    case null:
      return "running";
    case "success":
      return "succeeded";
    case "failure":
      return "failed";
    default:
      return conclusion.replaceAll("_", " ");
  }
}
