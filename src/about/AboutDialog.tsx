import { useRef } from "react";
import { isRemote } from "../transport";
import { GitHubIcon } from "../icons";
import { byMinor, splitReleases } from "./releaseNotes";
import { openLink, REPO } from "./links";
import { SinceSeen } from "./SinceSeen";
import { useReleaseHistory } from "./useReleaseHistory";
import { useModal } from "./useModal";
import { useRestart } from "./useRestart";
import { ReleaseNotesBody } from "./ReleaseNotesBody";

// Opened from the version line. The notes are fetched from GitHub each time it opens.
// Restart is off while an update is under way, which restarts by itself.
export function AboutDialog({ version, updating, onClose }: { version: string; updating: boolean; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const close = useRef<HTMLButtonElement>(null);
  useModal(dialog, close);
  const { history, error } = useReleaseHistory();
  const { since, rest } = splitReleases(history, version);
  const { restarting, error: restartError, restart } = useRestart();
  return (
    <dialog ref={dialog} className="connect about" aria-labelledby="about-title" onClose={onClose}>
      <h2 id="about-title" className="about-title">
        Harness {version}
        <a className="about-github" href={REPO} aria-label="Harness on GitHub" title="Harness on GitHub" onClick={openLink}>
          <GitHubIcon />
        </a>
      </h2>
      <p className="muted about-tagline">Your projects and their Claude Code sessions in one window, on your Mac and your phone.</p>
      {since.length > 0 && <SinceSeen running={version} notes={since} />}
      <h3>Release notes</h3>
      <ReleaseNotesBody error={error} notes={rest && byMinor(rest)} />
      {restartError && <p className="error">Could not restart: {restartError}</p>}
      <div className="settings-row settings-actions">
        <button
          className="close"
          disabled={restarting || updating}
          aria-label={isRemote ? "Restart Harness on your Mac" : "Restart Harness"}
          onClick={restart}
        >
          {restarting ? "Restarting…" : "Restart"}
        </button>
        <button ref={close} className="close" data-primary onClick={() => dialog.current?.close()}>
          Close
        </button>
      </div>
    </dialog>
  );
}
