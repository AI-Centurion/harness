import { invoke } from "../transport";

// Turns backups on or off at the Mac. Resolves to the new backup key when turning on made one, which the user must
// see once (BackupKeyDialog), and null otherwise.
export function setBackups(on: boolean): Promise<string | null> {
  return on
    ? invoke<string | null>("enable_backup")
    : invoke("disable_backup").then(() => null);
}
