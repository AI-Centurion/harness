import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { BackupKey } from "./BackupKey";
import { BackupKeyDialog } from "./BackupKeyDialog";
import { BACKUP_REPO } from "./BackupOffer";
import { setBackups } from "./setBackups";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// backup.rs `Status`: the switch (null while never chosen, which counts as off), the last backup that worked in Unix
// seconds, the last one's error, and whether one is running now.
export type BackupStatus = {
  enabled: boolean | null;
  last_at: number | null;
  error: string | null;
  running: boolean;
};

// How often the panel asks again while a backup runs.
const RUNNING_POLL_MS = 2000;

// The Settings tab for backups: the switch, which runs the first backup when turned on, the last backup's time or
// error, and Show key. At the Mac only.
export function BackupSetting() {
  const [status, setStatus] = useState<BackupStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [newKey, setNewKey] = useState<string | null>(null);
  const [shownKey, setShownKey] = useState<string | null>(null);
  const load = () =>
    invoke<BackupStatus>("backup_status").then(setStatus, (e) =>
      setError(String(e)),
    );
  useEffect(() => void (!isRemote && load()), []);
  useEffect(() => {
    if (!status?.running) return;
    const timer = setTimeout(load, RUNNING_POLL_MS);
    return () => clearTimeout(timer);
  }, [status]);
  if (isRemote)
    return <p className="muted">Backups are set up in Harness on your Mac.</p>;

  const toggle = (on: boolean) => {
    setError(null);
    setBackups(on).then(
      (key) => {
        setNewKey(key);
        setStatus((s) => s && { ...s, enabled: on, running: on || s.running });
      },
      (e) => setError(String(e)),
    );
  };
  const showKey = () =>
    invoke<string>("backup_key").then(setShownKey, (e) => setError(String(e)));
  return (
    <div className="backup-settings">
      <h3>Backups</h3>
      <div className="settings-row">
        <label>
          <input
            type="checkbox"
            disabled={!status}
            checked={!!status?.enabled}
            onChange={(e) => toggle(e.target.checked)}
          />{" "}
          Back up the database to GitHub every night
        </label>
        <HelpTip about="Backups" links={[HELP_LINKS.privateRepos]}>
          <p>
            At 3 am, while Harness is open, the database goes to the private{" "}
            <code>{BACKUP_REPO}</code> repository in your GitHub account, in a
            folder per month: a copy with its secrets blanked, and the whole
            database encrypted with your backup key.
          </p>
          <p>
            Each new month squashes the repository's history, so it keeps one
            backup per finished month.
          </p>
        </HelpTip>
      </div>
      {status && <LastBackup status={status} />}
      {shownKey ? (
        <BackupKey backupKey={shownKey} />
      ) : (
        <button type="button" onClick={showKey}>
          Show key
        </button>
      )}
      {error && <p className="error">{error}</p>}
      {newKey && (
        <BackupKeyDialog backupKey={newKey} onClose={() => setNewKey(null)} />
      )}
    </div>
  );
}

// The running backup, else the last one's error, else when the last backup worked.
function LastBackup({ status }: { status: BackupStatus }) {
  if (status.running) return <p>Backing up…</p>;
  if (status.error)
    return <p className="error">The last backup failed: {status.error}</p>;
  if (status.last_at)
    return (
      <p>Last backed up {new Date(status.last_at * 1000).toLocaleString()}.</p>
    );
  return <p className="muted">No backup yet.</p>;
}
