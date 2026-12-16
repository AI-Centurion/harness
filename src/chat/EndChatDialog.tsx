import { useEffect, useRef, useState } from "react";

// Confirms ending the chat, saying everything it deletes first. Cancel comes first, so Enter on opening does not end it.
// `onEnd` answers whether it ended; when it did not, the chat shows the error and the dialog stays.
export function EndChatDialog({ title, onEnd, onClose }: { title: string; onEnd: () => Promise<boolean>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [ending, setEnding] = useState(false);
  useEffect(() => dialog.current?.showModal(), []);
  async function confirm() {
    setEnding(true);
    if (await onEnd()) dialog.current?.close();
    else setEnding(false);
  }
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="end-chat-title" onClose={onClose} onCancel={(e) => ending && e.preventDefault()}>
      <h2 id="end-chat-title">End {title}?</h2>
      <p>Ending the chat cannot be undone. It:</p>
      <ul className="end-chat-effects">
        <li>deletes every message in the chat</li>
        <li>stops the chat's Claude, so its next @Claude starts a new one that knows nothing of this chat</li>
        <li>removes every invite to the chat, so the people you invited can no longer read its projects</li>
      </ul>
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={ending} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button type="button" className="close" disabled={ending} data-primary data-danger onClick={confirm}>
          {ending ? "Ending…" : "End chat"}
        </button>
      </div>
    </dialog>
  );
}
