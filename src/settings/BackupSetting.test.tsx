// Settings → Backups and the setup page's offer: turning backups on shows the new key once, Show key shows it again.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { BackupSetting } from "./BackupSetting";
import { BackupOffer } from "./BackupOffer";
import { backupAnswers, MOCK_BACKUP_KEY } from "../mock/backup";

const calls = (cmd: string) =>
  vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd);

function backEnd(on: boolean, overrides: Record<string, () => unknown> = {}) {
  const answers: Record<string, () => unknown> = {
    ...backupAnswers(on),
    ...overrides,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string) =>
    answers[cmd]?.()) as typeof invoke);
}

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
  backEnd(false);
});

test("turning backups on shows the new key in a dialog, and the last backup's time once it has run", async () => {
  render(<BackupSetting />);
  expect(await screen.findByText("No backup yet.")).toBeTruthy();
  fireEvent.click(
    screen.getByRole("checkbox", { name: /Back up the database/ }),
  );
  expect(
    await screen.findByRole("heading", { name: "Save your backup key" }),
  ).toBeTruthy();
  expect(screen.getByText(MOCK_BACKUP_KEY)).toBeTruthy();
  expect(screen.getByText("Backing up…")).toBeTruthy();
  expect(
    await screen.findByText(/Last backed up/, undefined, { timeout: 3000 }),
  ).toBeTruthy();
});

test("Show key shows the kept key, and turning backups off calls the back end", async () => {
  backEnd(true);
  render(<BackupSetting />);
  const box = (await screen.findByRole("checkbox", {
    name: /Back up the database/,
  })) as HTMLInputElement;
  await waitFor(() => expect(box.checked).toBe(true));
  fireEvent.click(screen.getByRole("button", { name: "Show key" }));
  expect(await screen.findByText(MOCK_BACKUP_KEY)).toBeTruthy();
  fireEvent.click(box);
  await waitFor(() => expect(box.checked).toBe(false));
  expect(calls("disable_backup")).toHaveLength(1);
});

test("a failed backup shows its error", async () => {
  backEnd(true, {
    backup_status: () => ({
      enabled: true,
      last_at: null,
      error: "gh is not signed in",
      running: false,
    }),
  });
  render(<BackupSetting />);
  expect(
    await screen.findByText("The last backup failed: gh is not signed in"),
  ).toBeTruthy();
});

test("a status that fails to load shows the error and leaves the switch off", async () => {
  backEnd(true, { backup_status: () => Promise.reject("database is locked") });
  render(<BackupSetting />);
  expect(await screen.findByText("database is locked")).toBeTruthy();
  expect((screen.getByRole("checkbox") as HTMLInputElement).disabled).toBe(
    true,
  );
});

test("the setup offer's Yes turns backups on and shows the key; No turns them off", async () => {
  const { unmount } = render(<BackupOffer choice={null} />);
  fireEvent.click(screen.getByRole("button", { name: "Yes, back up" }));
  expect(
    await screen.findByRole("heading", { name: "Save your backup key" }),
  ).toBeTruthy();
  expect(screen.getByText(/are on/)).toBeTruthy();
  unmount();
  render(<BackupOffer choice={null} />);
  fireEvent.click(screen.getByRole("button", { name: "No" }));
  expect(await screen.findByText(/are off/)).toBeTruthy();
  expect(calls("disable_backup")).toHaveLength(1);
});

test("the setup offer shows nothing from a back end without backups, and the choice once made", () => {
  const { container, rerender } = render(<BackupOffer choice={undefined} />);
  expect(container.textContent).toBe("");
  rerender(<BackupOffer choice={false} />);
  expect(screen.getByText(/are off/)).toBeTruthy();
});

test("the new key's Copy button copies it, and I saved it closes the dialog", async () => {
  const writeText = vi.fn(async () => {});
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  render(<BackupOffer choice={null} />);
  fireEvent.click(screen.getByRole("button", { name: "Yes, back up" }));
  fireEvent.click(await screen.findByRole("button", { name: "Copy the backup key" }));
  expect(await screen.findByRole("button", { name: "Copied" })).toBeTruthy();
  expect(writeText).toHaveBeenCalledWith(MOCK_BACKUP_KEY);
  fireEvent.click(screen.getByRole("button", { name: "I saved it" }));
  await waitFor(() => expect(screen.queryByRole("heading", { name: "Save your backup key" })).toBeNull());
});
