import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { ArchivedItemView } from "../metrics";
import { Props, show, settle, btn, quiet, archived } from "./QueueColumn.helpers";

// The archive lists head (with two spawned items) and a lone item.
const chat = { error: null, onOpen: () => {}, onStart: async () => true };
const openArchive = async (over: Partial<Props> = {}) => {
  const head = archived({ id: 40, description: "Head item", group_id: 40, spawned: { before_pr: 1, follow_up: 1 }, group_times_line: "Group took 9 min" });
  const kid1 = archived({ id: 41, description: "First spawned", group_id: 40, spawn_kind: "checks", spawn_type: "follow_up" });
  const kid2 = archived({ id: 42, description: "Second spawned", group_id: 40 });
  const lone = archived({ id: 50, description: "Lone item" });
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "list_archived_queue" ? [lone, head, kid1, kid2] : quiet(cmd)));
  const r = show(over);
  fireEvent.click(btn("Archive"));
  await settle();
  return { ...r, head, kid1, kid2, lone };
};

const archiveTitle = (id: number) => archiveRow(id).querySelector(".queue-title")!.textContent;
const archiveRow = (id: number) => document.querySelector<HTMLElement>(`.queue-archive [data-id="${id}"]`)!;

test("an archive row shows the item's number, title and links as a live one, with spawned items nested under their group's first", async () => {
  await openArchive();
  expect([40, 41, 50].map(archiveTitle)).toEqual(["T40 Head item", "T41 First spawned", "T50 Lone item"]);
  expect(archiveRow(40).querySelector(".queue-state")).toBeNull();
  expect(btn("Ticket", archiveRow(40)).disabled).toBe(false);
  expect(archiveRow(40).closest("ol")!.querySelector("details")).toBeNull();
  expect(screen.queryByText(/Group of/)).toBeNull();
  expect(screen.queryByText("The report")).toBeNull();
  const spawned = archiveRow(40).closest("li")!.querySelector(".queue-archive-spawned")!;
  expect([...spawned.querySelectorAll("[data-id]")].map((e) => e.querySelector(".queue-title")!.textContent)).toEqual(["T41 First spawned", "T42 Second spawned"]);
  expect(archiveRow(50).closest("li")!.querySelector(".queue-archive-spawned")).toBeNull();
});

test("clicking an archive row opens it, with its group's size when it leads one, and marks the open one", async () => {
  const { p, head, kid1, rerender } = await openArchive();
  fireEvent.click(btn("T40 Head item"));
  expect(p.onOpenArchived).toHaveBeenLastCalledWith({ item: head, group: 3 });
  fireEvent.click(btn("T41 First spawned"));
  expect(p.onOpenArchived).toHaveBeenLastCalledWith({ item: kid1, group: 1 });
  rerender({ openArchived: 41 });
  expect(archiveRow(41).className).toBe("queue-item archived open");
  expect(btn("T41 First spawned").getAttribute("aria-current")).toBe("true");
  expect(archiveRow(40).className).toBe("queue-item archived");
});

test("an archived item's Ticket link opens it, once", async () => {
  const { p, lone } = await openArchive();
  fireEvent.click(btn("Ticket", archiveRow(50)));
  expect(vi.mocked(p.onOpenArchived).mock.calls).toEqual([[{ item: lone, group: 1 }]]);
});

test("in a narrow queue an archived item is a tile with its number and title, which opens it", async () => {
  const { p, kid1, rerender } = await openArchive({ width: 300 });
  expect(archiveRow(41).textContent).toBe("T41 First spawned");
  fireEvent.click(archiveRow(41));
  expect(p.onOpenArchived).toHaveBeenLastCalledWith({ item: kid1, group: 1 });
  rerender({ openArchived: 41 });
  expect(archiveRow(41).className).toBe("queue-item archived open");
});

test("a link to an archived item opens it and scrolls its row into view", async () => {
  const scroll = vi.fn();
  Element.prototype.scrollIntoView = scroll;
  Element.prototype.getAnimations = () => [];
  try {
    const { p, kid2, rerender } = await openArchive();
    rerender({ target: { id: 42, deleted: false } });
    await settle();
    expect(p.onOpenArchived).toHaveBeenCalledWith({ item: kid2, group: 1 });
    expect(p.onTargetShown).toHaveBeenCalled();
    expect(scroll).toHaveBeenCalledWith({ block: "center", behavior: "smooth" });
    expect(scroll.mock.contexts[0]).toBe(archiveRow(42));
  } finally {
    delete (Element.prototype as Partial<Element>).scrollIntoView;
    delete (Element.prototype as Partial<Element>).getAnimations;
  }
});

test("the archive loads 100 rows, and the next ones when its end scrolls into view", async () => {
  let seen: IntersectionObserverCallback = () => {};
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(cb: IntersectionObserverCallback) {
        seen = cb;
      }
      observe() {}
      disconnect() {}
    },
  );
  const rows = Array.from({ length: 105 }, (_, n) => archived({ id: 1000 + n, description: `Item ${n}` }));
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd !== "list_archived_queue") return quiet(cmd);
    const { offset, limit } = args as { offset: number; limit: number };
    return rows.slice(offset, offset + limit);
  });
  show();
  fireEvent.click(btn("Archive"));
  await settle();
  const shownRows = () => document.querySelectorAll(".queue-archive [data-id]").length;
  expect(shownRows()).toBe(100);
  const more = () => document.querySelector(".queue-archive-more");
  expect(more()).not.toBeNull();
  // A second sighting while the page is loading does not ask again.
  act(() => {
    seen([{ isIntersecting: true } as IntersectionObserverEntry], {} as IntersectionObserver);
    seen([{ isIntersecting: true } as IntersectionObserverEntry], {} as IntersectionObserver);
  });
  await settle();
  const pages = vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_archived_queue").map(([, a]) => (a as { offset: number }).offset);
  expect(pages).toEqual([0, 100]);
  expect(shownRows()).toBe(105);
  expect(btn(/Item 104$/)).toBeTruthy();
  expect(more()).toBeNull();
});

test("the archive search asks for matching titles and says when none match", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) =>
    cmd === "list_archived_queue" ? ((args as { search: string | null }).search ? [] : [archived({ id: 70, description: "Fix login" })]) : quiet(cmd),
  );
  show();
  fireEvent.click(btn("Archive"));
  await settle();
  expect(btn("T70 Fix login")).toBeTruthy();
  fireEvent.change(screen.getByRole("searchbox", { name: "Search archived titles" }), { target: { value: " zzz " } });
  await act(() => new Promise((r) => setTimeout(r, 250)));
  expect(vi.mocked(invoke)).toHaveBeenLastCalledWith("list_archived_queue", { project: "proj", deleted: false, search: "zzz", offset: 0, limit: 100, untilId: null });
  expect(screen.getByText("No titles match.")).toBeTruthy();
  fireEvent.change(screen.getByRole("searchbox"), { target: { value: "" } });
  await act(() => new Promise((r) => setTimeout(r, 250)));
  expect(btn("T70 Fix login")).toBeTruthy();
});

test("the archive with nothing in it says so", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "list_archived_queue" ? [] : quiet(cmd)));
  show();
  fireEvent.click(btn("Archive"));
  await settle();
  expect(screen.getByText("Nothing archived yet.")).toBeTruthy();
});

test("the middle pane shows an archived item's times, report and, for a group's first item, the group's sums", () => {
  const head = archived({ id: 60, description: "Head item", spawned: { before_pr: 1, follow_up: 2 }, group_times_line: "Group took 9 min", group_usage_line: "3 sessions" });
  const { rerender } = render(<ArchivedItemView item={head} group={4} projects={[]} chat={chat} />);
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Head item");
  expect(screen.getByText("Took 5 min")).toBeTruthy();
  expect(screen.getByText("1 session")).toBeTruthy();
  expect(screen.getByText("The report")).toBeTruthy();
  expect(screen.getByText(/^Group of 4/).textContent).toBe("Group of 4: spawned 1 before the pull request and 2 after it · Group took 9 min · 3 sessions");
  rerender(<ArchivedItemView item={archived({ id: 61, worker_report: null })} group={1} projects={[]} chat={chat} />);
  expect(screen.queryByText(/Group of/)).toBeNull();
  expect(screen.getByText("No report.")).toBeTruthy();
});
