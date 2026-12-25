import { useEffect, useRef, useState } from "react";
import { hasWorker, itemTitle, type QueueItem } from "../util";
import { ArchiveButtons } from "./ArchiveButtons";
import { showDialog } from "../follow/showDialog";

// What archiving the item does: its agent, if it has one, is closed, its working tree is freed, and its pull request,
// if it has one, stays open or is closed.
function describeArchive(item: QueueItem, openPr: number | null) {
  const agent = hasWorker(item) || item.state === "talking" ? "Its agent is closed. " : "";
  const pr = openPr ? ` Pull request #${openPr} can stay open or be closed on GitHub.` : "";
  return `${agent}It leaves the queue and its working tree goes back to the pool.${pr}`;
}

// Confirms archiving a queue item in any state. One with a pull request asks whether to close it too. Cancel comes first,
// so Enter on opening does not archive.
export function ArchiveItemDialog({ item, error, onArchive, onClose }: { item: QueueItem; error: string | null; onArchive: (closePr: boolean) => Promise<boolean>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [archiving, setArchiving] = useState(false);
  const openPr = item.pr_merged ? null : item.pr_number;
  useEffect(() => showDialog(dialog.current), []);
  const archive = async (closePr: boolean) => {
    setArchiving(true);
    if (await onArchive(closePr)) dialog.current?.close();
    else setArchiving(false);
  };
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="archive-item-title" onClose={onClose} onCancel={(e) => archiving && e.preventDefault()}>
      <h2 id="archive-item-title">Archive “{itemTitle(item)}”?</h2>
      <p>{describeArchive(item, openPr)}</p>
      {error && !archiving && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={archiving} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <ArchiveButtons pr={openPr} archiving={archiving} archive={archive} />
      </div>
    </dialog>
  );
}
