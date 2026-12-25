import { useEffect, useRef, useState } from "react";
import { type Project } from "../util";
import { showDialog } from "../follow/showDialog";

export function ArchiveDialog({ project, onArchive, onClose }: { project: Project; onArchive: () => Promise<string | null>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [archiving, setArchiving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => showDialog(dialog.current), []);

  // On success the parent closes the dialog by unmounting it.
  async function archive() {
    setArchiving(true);
    setError(await onArchive());
    setArchiving(false);
  }

  return (
    <dialog
      ref={dialog}
      className="connect"
      aria-labelledby="archive-title"
      onClose={onClose}
      onCancel={(e) => archiving && e.preventDefault()}
    >
      <h2 id="archive-title">Archive {project.name}?</h2>
      <p>
        This stops the project's queue workers and its conversations. Any work they are doing is interrupted.
      </p>
      <p>Unarchiving brings the project back with its queue.</p>
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={archiving} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button type="button" className="close" disabled={archiving} data-primary onClick={archive}>
          {archiving ? "Archiving…" : "Archive"}
        </button>
      </div>
    </dialog>
  );
}
