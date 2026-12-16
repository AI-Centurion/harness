import { useEffect, useRef } from "react";
import { type Cold, coldNote } from "../../util";

export function ColdWarning({ cold, answer }: { cold: Cold; answer: (send: boolean) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const send = useRef(false);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="cold-title" aria-describedby="cold-text" onClose={() => answer(send.current)}>
      <h2 id="cold-title">Send to an idle session?</h2>
      <p id="cold-text">
        {coldNote(cold)} Claude keeps a session's context ready for one hour; after that the whole context is sent and
        paid for again.
      </p>
      <p>Send anyway, or cancel and keep your text.</p>
      <div className="settings-row settings-actions">
        <button type="button" className="close" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button type="button" className="close" data-primary onClick={() => ((send.current = true), dialog.current?.close())}>
          Send anyway
        </button>
      </div>
    </dialog>
  );
}
