import { openLink } from "../about/links";
import type { Timer } from "./timers";

// Where a GitHub timer runs and what its last change waits for, with the pull request to merge. Also shown for one that
// moved to the Mac, until the repository's workflow no longer fires it. Nothing for a timer that only ever ran on the Mac.
export function GitHubTimerState({ timer }: { timer: Timer }) {
  return (
    <>
      {timer.repository && !timer.removed && <RunsOnGitHub timer={timer} />}
      <LastChange timer={timer} />
      {timer.leaving_repository && !timer.removed && (
        <p className="muted">
          Until that is merged it runs in {timer.leaving_repository}, and only then {timer.repository ? `in ${timer.repository}` : "on this Mac"}.
        </p>
      )}
    </>
  );
}

function RunsOnGitHub({ timer }: { timer: Timer }) {
  return (
    <p className="muted">
      Runs on GitHub: {timer.repository}
      {timer.timezone && `, ${timer.timezone} time`}
      {timer.secrets.length > 0 && `. Secrets: ${timer.secrets.join(", ")}`}
    </p>
  );
}

// How far the timer's last change is on its way to GitHub; nothing once it is in effect.
function LastChange({ timer }: { timer: Timer }) {
  return (
    <>
      {timer.publish_error && <p className="error">The change could not be put in a pull request, and Harness tries again every 2 minutes: {timer.publish_error}</p>}
      {timer.pull_request ? (
        <p>
          {timer.removed ? "The timer is deleted once" : "The last change takes effect once"} its{" "}
          <a href={timer.pull_request} onClick={openLink}>
            pull request
          </a>{" "}
          is merged.
        </p>
      ) : (
        timer.unpublished_changes > 0 && !timer.publish_error && <p>Harness is opening a pull request in {timer.leaving_repository || timer.repository} for the last change.</p>
      )}
    </>
  );
}
