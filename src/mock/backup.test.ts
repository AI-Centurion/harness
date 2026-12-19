// The mock back end's backup commands, as the browser mock (npm run mock) answers them.
import { expect, test } from "vitest";
import { backupAnswers, MOCK_BACKUP_KEY } from "./backup";

test("the busy queue starts with backups on, a backup done and its key kept", async () => {
  const backup = backupAnswers(true);
  expect(backup.backup_status()).toMatchObject({ enabled: true, last_at: expect.any(Number), error: null, running: false });
  expect(backup.enable_backup()).toBeNull();
  expect(await backup.backup_key()).toBe(MOCK_BACKUP_KEY);
  backup.disable_backup();
  expect(backup.backup_status().enabled).toBe(false);
});

test("unanswered, backups have no key until turned on, which hands back the key once", async () => {
  const backup = backupAnswers(false);
  expect(backup.backup_status()).toEqual({ enabled: null, last_at: null, error: null, running: false });
  await expect(backup.backup_key()).rejects.toMatch("turn backups on first");
  expect(backup.enable_backup()).toBe(MOCK_BACKUP_KEY);
  expect(backup.backup_status()).toMatchObject({ enabled: true, last_at: expect.any(Number) });
  expect(backup.enable_backup()).toBeNull();
});
