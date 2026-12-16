import { useEffect, useRef } from "react";

export function SecretSaved({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="secret-saved-title" onClose={onClose}>
      <h2 id="secret-saved-title">Secret sent to the Mac</h2>
      <p>Now clear it from this phone's clipboard: copy some other text, so the secret is not pasted somewhere by mistake.</p>
      <div className="settings-row settings-actions">
        <button type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          OK
        </button>
      </div>
    </dialog>
  );
}
