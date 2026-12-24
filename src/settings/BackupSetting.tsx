import { useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { BackupKey } from "./BackupKey";
import { BackupKeyDialog } from "./BackupKeyDialog";
import { BACKUP_REPO } from "./BackupOffer";
import { setBackups } from "./setBackups";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";
import { SettingsCard } from "./window/SettingsCard";
import { SettingsRow, Switch } from "./window/SettingsRow";
import { StatusPill } from "./window/StatusPill";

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
    return (
      <>
        <SettingsCard icon="archive" tone="ok" title="Nightly backup to GitHub" />
        <p className="settings-note">Set up backups in Harness on your Mac.</p>
      </>
    );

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
    <>
      <SettingsCard
        icon="archive"
        tone="ok"
        title="Nightly backup to GitHub"
        help={
          <HelpTip about="Backups" links={[HELP_LINKS.privateRepos]}>
            <p>
              At 3 am, while Harness is open, the database goes to the private <code>{BACKUP_REPO}</code> repository in your GitHub account, in a
              folder per month: a copy with its secrets blanked, and the whole database encrypted with your backup key.
            </p>
            <p>Each new month squashes the repository's history, so it keeps one backup per finished month.</p>
          </HelpTip>
        }
        end={<Switch aria-label="Nightly backup to GitHub" disabled={!status} on={!!status?.enabled} setOn={toggle} />}
      >
        {status && <LastBackup status={status} />}
        <SettingsRow icon="key" name="Backup key" wide={!!shownKey}>
          {shownKey ? (
            <BackupKey backupKey={shownKey} />
          ) : (
            <button type="button" className="close" onClick={showKey}>
              Show key
            </button>
          )}
        </SettingsRow>
        {error && <p className="error">{error}</p>}
      </SettingsCard>
      {newKey && <BackupKeyDialog backupKey={newKey} onClose={() => setNewKey(null)} />}
    </>
  );
}

// The running backup, else the last one's error, else when the last backup worked.
function LastBackup({ status: { running, error, last_at } }: { status: BackupStatus }) {
  const time = last_at !== null && new Date(last_at * 1000).toLocaleString();
  return (
    <>
      <SettingsRow icon="clock" name="Last backup" note={time || (running ? undefined : "None yet")}>
        {running ? (
          <StatusPill tone="muted">Backing up…</StatusPill>
        ) : error ? (
          <StatusPill tone="error">Failed</StatusPill>
        ) : (
          time && <StatusPill tone="ok">Backed up</StatusPill>
        )}
      </SettingsRow>
      {!running && error && <p className="error">{error}</p>}
    </>
  );
}
