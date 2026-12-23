import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { ArchiveItemDialog } from "../queue";
import { item, later, btn, text } from "./queue.helpers";

type ArchiveProps = Parameters<typeof ArchiveItemDialog>[0];

function archiveDialog(over: Partial<ArchiveProps> = {}) {
  const p: ArchiveProps = { item: item({ description: "Fix it" }), error: null, onArchive: vi.fn(async () => true), onClose: vi.fn(), ...over };
  const r = render(<ArchiveItemDialog {...p} />);
  return { ...r, p, dialog: r.container.querySelector("dialog")! };
}

test("the archive dialog opens on Cancel, and Cancel closes it without archiving", () => {
  const { p, dialog } = archiveDialog();
  expect(dialog.open).toBe(true);
  expect(screen.getByRole("dialog", { name: "Archive “Fix it”?" })).toBe(dialog);
  expect(text(dialog)).toBe("It leaves the queue and its working tree goes back to the pool.");
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Cancel", "Archive item"]);
  expect(btn("Archive item").hasAttribute("data-primary")).toBe(true);
  fireEvent.click(btn("Cancel"));
  expect(dialog.open).toBe(false);
  expect(p.onClose).toHaveBeenCalledTimes(1);
  expect(p.onArchive).not.toHaveBeenCalled();
});

test("the archive dialog says an item's agent is closed", () => {
  for (const state of ["working", "checks", "talking"] as const) {
    const { dialog, unmount } = archiveDialog({ item: item({ state }) });
    expect(text(dialog)).toBe("Its agent is closed. It leaves the queue and its working tree goes back to the pool.");
    unmount();
  }
});

test("archiving an item without a pull request shows Archiving… and closes", async () => {
  const done = later<boolean>();
  const { p, dialog } = archiveDialog({ onArchive: vi.fn(() => done.promise) });
  fireEvent.click(btn("Archive item"));
  expect(p.onArchive).toHaveBeenCalledWith(false);
  expect(btn("Archiving…").disabled).toBe(true);
  expect(btn("Cancel").disabled).toBe(true);
  // Escape does not close it while it archives.
  expect(fireEvent(dialog, new Event("cancel", { cancelable: true }))).toBe(false);
  await act(async () => done.resolve(true));
  expect(dialog.open).toBe(false);
  expect(p.onClose).toHaveBeenCalledTimes(1);
});

test("an archive that fails stays open with its buttons back and shows the error", async () => {
  const { dialog, rerender, p } = archiveDialog({ onArchive: vi.fn(async () => false), error: "Not now" });
  expect(dialog.querySelector(".error")!.textContent).toBe("Not now");
  await act(async () => fireEvent.click(btn("Archive item")));
  expect(dialog.open).toBe(true);
  expect(btn("Archive item").disabled).toBe(false);
  expect(fireEvent(dialog, new Event("cancel", { cancelable: true }))).toBe(true);
  rerender(<ArchiveItemDialog {...p} error={null} />);
  expect(dialog.querySelector(".error")).toBeNull();
});

test("an item with a pull request archives with it kept open or closed", async () => {
  const done = later<boolean>();
  const onArchive = vi.fn(() => done.promise);
  const { dialog } = archiveDialog({ item: item({ pr_number: 12 }), onArchive, error: "Earlier" });
  expect(text(dialog)).toBe("It leaves the queue and its working tree goes back to the pool. Pull request #12 can stay open or be closed on GitHub.");
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Cancel", "Archive and close #12", "Archive, keep #12 open"]);
  expect(btn("Archive, keep #12 open").hasAttribute("data-primary")).toBe(true);
  expect(btn("Archive and close #12").hasAttribute("data-primary")).toBe(false);
  fireEvent.click(btn("Archive and close #12"));
  expect(onArchive).toHaveBeenLastCalledWith(true);
  expect(btn("Archiving…").disabled).toBe(true);
  expect(btn("Archive and close #12").disabled).toBe(true);
  expect(dialog.querySelector(".error")).toBeNull();
  await act(async () => done.resolve(false));
  fireEvent.click(btn("Archive, keep #12 open"));
  expect(onArchive).toHaveBeenLastCalledWith(false);
});

// --- Chat button, through BriefView ---

test("archiving an item whose pull request has merged does not offer to close it", () => {
  const { dialog } = archiveDialog({ item: item({ state: "review", pr_number: 9, pr_merged: true }) });
  expect(text(dialog)).toBe("It leaves the queue and its working tree goes back to the pool.");
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Cancel", "Archive item"]);
});
