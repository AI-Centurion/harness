import { useEffect, useRef, useState } from "react";
import { itemTitle, type QueueItem } from "../util";
import { showDialog } from "../follow/showDialog";

// Confirms deleting a queue item. Cancel comes first, so Enter on opening does not delete.
export function DeleteItemDialog({ item, error, onDelete, onClose }: { item: QueueItem; error: string | null; onDelete: () => Promise<boolean>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [deleting, setDeleting] = useState(false);
  useEffect(() => showDialog(dialog.current), []);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="delete-item-title" onClose={onClose} onCancel={(e) => deleting && e.preventDefault()}>
      <h2 id="delete-item-title">Delete “{itemTitle(item)}”?</h2>
      <p>This removes the item and its ticket from the queue and cannot be undone.</p>
      {error && !deleting && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={deleting} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button
          type="button"
          className="close"
          disabled={deleting}
          data-primary
          onClick={async () => {
            setDeleting(true);
            if (await onDelete()) dialog.current?.close();
            else setDeleting(false);
          }}
        >
          {deleting ? "Deleting…" : "Delete item"}
        </button>
      </div>
    </dialog>
  );
}
