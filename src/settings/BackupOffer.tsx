import { useState } from "react";
import { setBackups } from "./setBackups";
import { BackupKeyDialog } from "./BackupKeyDialog";

export const BACKUP_REPO = "harness-db-backup";

// The setup page's line about backups: until the user answers, the offer with Yes (the default) and No; then what
// was chosen. `choice` is the back end's (setup.rs `Check.backup`); undefined from a back end without backups.
export function BackupOffer({
  choice,
}: {
  choice: boolean | null | undefined;
}) {
  const [chosen, setChosen] = useState<boolean | null>(null);
  const [newKey, setNewKey] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  if (choice === undefined) return null;
  const answer = chosen ?? choice;
  const choose = (on: boolean) => {
    setError(null);
    setBackups(on).then(
      (key) => {
        setNewKey(key);
        setChosen(on);
      },
      (e) => setError(String(e)),
    );
  };
  return (
    <div className="backup-offer">
      {answer === null ? (
        <>
          <p>
            By default, Harness creates a private <code>{BACKUP_REPO}</code>{" "}
            repository in your GitHub account and backs up its database there
            every night at 3 am.
          </p>
          <div className="backup-offer-buttons">
            <button type="button" data-primary onClick={() => choose(true)}>
              Yes, back up
            </button>
            <button type="button" onClick={() => choose(false)}>
              No
            </button>
          </div>
        </>
      ) : (
        <p className="muted">
          Backups to <code>{BACKUP_REPO}</code> are {answer ? "on" : "off"}. You
          can change this in Settings → Backups.
        </p>
      )}
      {error && <p className="error">{error}</p>}
      {newKey && (
        <BackupKeyDialog backupKey={newKey} onClose={() => setNewKey(null)} />
      )}
    </div>
  );
}
