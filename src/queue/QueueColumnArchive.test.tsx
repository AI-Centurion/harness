import { fireEvent, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { item, show, settle, btn } from "./QueueColumn.helpers";

// --- the archive ---

test("opening the archive leaves one Queue row above it, which closes it", async () => {
  const { aside, tickets } = show({ items: [item({ id: 9 })], limit: [1, 2] });
  const archive = btn("Archive");
  expect(archive.getAttribute("aria-expanded")).toBe("false");
  const inert = () => [tickets, aside.querySelector(".queue-archive-tickets")!].map((el) => el.hasAttribute("inert"));
  expect(inert()).toEqual([false, true]);
  expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("list_archived_queue", expect.anything());
  expect(screen.queryByRole("button", { name: "Queue" })).toBeNull();
  fireEvent.click(archive);
  await settle();
  expect(archive.getAttribute("aria-expanded")).toBe("true");
  expect(aside.className).toBe("queue archive-open");
  expect(inert()).toEqual([true, false]);
  expect(screen.queryByRole("button", { name: /New item/ })).toBeNull();
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("list_archived_queue", { project: "proj", deleted: false, search: null, offset: 0, limit: 100, untilId: null });
  fireEvent.click(btn("Queue"));
  expect(archive.getAttribute("aria-expanded")).toBe("false");
  expect(aside.className).toBe("queue");
  expect(inert()).toEqual([false, true]);
  // Reopening keeps the archive it fetched.
  fireEvent.click(archive);
  fireEvent.click(archive);
  await settle();
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_archived_queue")).toHaveLength(1);
});

test("the archive keeps a narrow queue's grid", () => {
  const { aside } = show({ items: [item({ id: 5, state: "review" })], width: 300 });
  expect(aside.className).toBe("queue grid fit");
  fireEvent.click(btn("Archive"));
  expect(aside.className).toBe("queue archive-open grid fit");
  fireEvent.click(btn("Queue"));
  expect(aside.className).toBe("queue grid fit");
});

test("a link to an archived item opens the archive", async () => {
  const { aside, rerender } = show();
  rerender({ target: { id: 3, deleted: true } });
  await settle();
  expect(aside.className).toBe("queue archive-open");
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("list_archived_queue", { project: "proj", deleted: true, search: null, offset: 0, limit: 100, untilId: 3 });
});

test("the Archive section is open or closed per project", async () => {
  const { aside, rerender } = show();
  const archiveOpen = () => btn("Archive").getAttribute("aria-expanded");
  fireEvent.click(btn("Archive"));
  await settle();
  expect(archiveOpen()).toBe("true");
  expect(localStorage.getItem("queueArchive:proj")).toBe("1");
  rerender({ project: "other" });
  await settle();
  expect(archiveOpen()).toBe("false");
  expect(aside.className).toBe("queue");
  expect(localStorage.getItem("queueArchive:other")).toBeNull();
  rerender({ project: "proj" });
  await settle();
  expect(archiveOpen()).toBe("true");
  expect(aside.className).toBe("queue archive-open");
  fireEvent.click(btn("Archive"));
  expect(localStorage.getItem("queueArchive:proj")).toBeNull();
});

test("the archive list is fetched again for a project it was not opened in", async () => {
  const { rerender } = show();
  fireEvent.click(btn("Archive"));
  await settle();
  rerender({ project: "other" });
  await settle();
  const fetched = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_archived_queue").map(([, a]) => (a as { project: string }).project);
  expect(fetched()).toEqual(["proj"]);
  fireEvent.click(btn("Archive"));
  await settle();
  expect(fetched()).toEqual(["proj", "other"]);
});

test("a link to an archived item opens that project's archive and saves it", async () => {
  const { rerender } = show();
  rerender({ target: { id: 3, deleted: false } });
  await settle();
  expect(localStorage.getItem("queueArchive:proj")).toBe("1");
});

test("an archive state that cannot be saved still opens and closes", () => {
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("full");
  });
  const { aside } = show();
  fireEvent.click(btn("Archive"));
  expect(aside.className).toBe("queue archive-open");
  vi.restoreAllMocks();
});

test("Show discarded items, shown while the archive is open, lists the discarded items instead", async () => {
  show({ items: [item({ id: 9 })] });
  expect(screen.queryByRole("checkbox", { name: "Show discarded items" })).toBeNull();
  fireEvent.click(btn("Archive"));
  await settle();
  const discarded = screen.getByRole("checkbox", { name: "Show discarded items" }) as HTMLInputElement;
  expect(discarded.checked).toBe(false);
  fireEvent.click(discarded);
  await settle();
  expect(discarded.checked).toBe(true);
  expect(vi.mocked(invoke)).toHaveBeenLastCalledWith("list_archived_queue", { project: "proj", deleted: true, search: null, offset: 0, limit: 100, untilId: null });
});
