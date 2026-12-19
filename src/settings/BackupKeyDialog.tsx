import { useEffect, useRef } from "react";
import { BackupKey } from "./BackupKey";

// Shown once, when turning backups on makes the backup key: the key, its Copy button, and why to save it.
export function BackupKeyDialog({
  backupKey,
  onClose,
}: {
  backupKey: string;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog
      ref={dialog}
      className="connect"
      aria-labelledby="backup-key-title"
      onClose={onClose}
    >
      <h2 id="backup-key-title">Save your backup key</h2>
      <p>
        This key alone opens the encrypted copy of your backups, on any
        computer. Save it in your password manager now: without it, the
        encrypted copy cannot be read. This Mac keeps it in its Keychain, and
        Settings → Backups shows it again.
      </p>
      <BackupKey backupKey={backupKey} />
      <div className="settings-row settings-actions">
        <button
          type="button"
          className="close"
          data-primary
          onClick={() => dialog.current?.close()}
        >
          I saved it
        </button>
      </div>
    </dialog>
  );
}
