import { openLink } from "../about/links";
import type { Timer } from "./timers";

// Where a GitHub timer runs and what its last change waits for, with the pull request to merge. Also shown for one that
// moved to the Mac, until the repository's workflow no longer fires it. Nothing for a timer that only ever ran on the Mac.
export function GitHubTimerState({ timer: t }: { timer: Timer }) {
  const firedIn = t.leaving_repository ?? t.repository;
  return (
    <>
      {t.repository && !t.removed && (
        <p className="muted">
          Runs on GitHub, in {t.repository}
          {t.timezone && `, by the clock of ${t.timezone}`}.{t.secrets.length > 0 && ` Its commands get ${t.secrets.join(", ")}.`}
        </p>
      )}
      {t.publish_error && <p className="error">The change could not be put in a pull request, and Harness tries again every 2 minutes: {t.publish_error}</p>}
      {t.pull_request ? (
        <p>
          {t.removed ? "The timer is deleted once" : "The last change takes effect once"} its{" "}
          <a href={t.pull_request} onClick={openLink}>
            pull request
          </a>{" "}
          is merged.
        </p>
      ) : (
        t.unpublished_changes > 0 && !t.publish_error && <p>Harness is opening a pull request in {firedIn} for the last change.</p>
      )}
      {t.leaving_repository && !t.removed && (
        <p className="muted">
          Until that is merged it runs in {t.leaving_repository}, and only then {t.repository ? `in ${t.repository}` : "on this Mac"}.
        </p>
      )}
    </>
  );
}
