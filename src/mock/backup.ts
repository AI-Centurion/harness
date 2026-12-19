// The backup commands: busy-queue starts with backups on and last night's backup done, the other scenarios with the
// setup page's offer unanswered. Turning backups on answers at once with a made-up key the first time, as the Mac
// would when it makes the key, and the backup it starts has finished by the next status.
import type { BackupStatus } from "../settings/BackupSetting";

export const MOCK_BACKUP_KEY = "mock-backup-key-x7Qp2Lr9Vb4Kd8Hs1Nw6Tj3Ye5Mc0Fa";
// 03:00 on the busy queue's day, in Unix seconds.
const LAST_NIGHT = 1765940400;

export function backupAnswers(on: boolean) {
  let status: BackupStatus = { enabled: on ? true : null, last_at: on ? LAST_NIGHT : null, error: null, running: false };
  let keyMade = on;
  return {
    backup_status: () => status,
    enable_backup: () => {
      const first = !keyMade;
      keyMade = true;
      status = { ...status, enabled: true, last_at: Math.floor(Date.now() / 1000), error: null };
      return first ? MOCK_BACKUP_KEY : null;
    },
    disable_backup: () => void (status = { ...status, enabled: false }),
    backup_key: () => (keyMade ? MOCK_BACKUP_KEY : Promise.reject("No backup key yet: turn backups on first.")),
  };
}
