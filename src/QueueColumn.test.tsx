import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ArchivedItemView } from "./metrics";
import { makeItem } from "./mock/fixtures";
import { BriefView, QueueColumn } from "./queue";
import { readOpen, useQueueState } from "./app/useQueueState";
import type { ArchivedItem, QueueItem } from "./util";

let nextId = 1;
const item = (over: Partial<QueueItem> = {}) => makeItem({ id: nextId++, ...over });
const chat = { error: null, onOpen: vi.fn(), onStart: vi.fn(async () => true) };

type Props = Parameters<typeof QueueColumn>[0];
const props = (over: Partial<Props> = {}): Props => ({
  project: "proj",
  name: "Harness",
  items: [],
  error: null,
  personas: null,
  phone: false,
  width: null,
  open: null,
  ahead: null,
  paused: false,
  limit: null,
  full: null,
  call: vi.fn(async () => true),
  busy: { items: new Map(), project: false },
  added: 0,
  onOpen: vi.fn(),
  onDelete: vi.fn(),
  onPr: vi.fn(),
  unread: new Set(),
  target: null,
  onTargetShown: vi.fn(),
  openArchived: null,
  onOpenArchived: vi.fn(),
  onNewItem: vi.fn(),
  ...over,
});

const show = (over: Partial<Props> = {}) => {
  const p = props(over);
  const r = render(<QueueColumn {...p} />);
  return { ...r, p, aside: r.container.querySelector("aside")!, rerender: (more: Partial<Props>) => r.rerender(<QueueColumn {...p} {...more} />) };
};
const settle = () => act(async () => {});
const li = (id: number) => document.querySelector<HTMLLIElement>(`li[data-id="${id}"]`)!;
const section = (to: string) => document.querySelector<HTMLElement>(`section[data-to="${to}"]`)!;
const heading = (label: string) => screen.getByRole("heading", { name: label });
const btn = (name: string | RegExp, el: HTMLElement = document.body) => within(el).getByRole<HTMLButtonElement>("button", { name });

let frames: FrameRequestCallback[];
beforeEach(() => {
  localStorage.clear();
  frames = [];
  vi.stubGlobal("requestAnimationFrame", vi.fn((cb: FrameRequestCallback) => frames.push(cb)));
  vi.stubGlobal("cancelAnimationFrame", vi.fn());
  vi.mocked(invoke).mockImplementation(quiet);
});
// Every command resolves to undefined, but the judge's verdicts and the archive to none.
const quiet = async (cmd: string) => (cmd === "pr_verdicts" || cmd === "list_archived_queue" ? [] : undefined);
afterEach(() => vi.unstubAllGlobals());

// --- the head ---

test("names the queue and adds an item from New item", () => {
  const { p, aside } = show();
  expect(aside.getAttribute("aria-label")).toBe("Queue of Harness");
  expect(aside.id).toBe("queue");
  expect(aside.className).toBe("queue");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Queue");
  const add = btn("New item");
  expect(add.title).toBe("Add an item to the project's queue.");
  fireEvent.click(add);
  expect(p.onNewItem).toHaveBeenCalledTimes(1);
});

test("a wide desktop shows the list, with no view buttons and nothing saved", () => {
  const { aside } = show();
  expect(aside.className).toBe("queue");
  expect(screen.queryByRole("button", { name: "List view" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Grid view" })).toBeNull();
  expect(localStorage.getItem("queueView")).toBeNull();
});

test("the phone shows the grid", () => {
  expect(show({ phone: true }).aside.className).toBe("queue grid");
});

test("on the phone, the drawer scrolls to the item the middle pane opens; the desktop list does not", () => {
  const scrolled: Element[] = [];
  const scrollIntoView = vi.fn(function (this: Element) {
    scrolled.push(this);
  });
  Element.prototype.scrollIntoView = scrollIntoView;
  try {
    const items = [item({ state: "queued" }), item({ state: "queued" })];
    const { rerender } = show({ items, phone: true, open: null });
    expect(scrollIntoView).not.toHaveBeenCalled();
    rerender({ items, phone: true, open: items[1].id });
    expect(scrolled).toEqual([li(items[1].id)]);
    expect(scrollIntoView).toHaveBeenCalledWith({ block: "center" });
    rerender({ items, phone: false, open: items[0].id });
    expect(scrolled).toHaveLength(1);
  } finally {
    delete (Element.prototype as Partial<Element>).scrollIntoView;
  }
});

test("a narrow queue shows the grid, and a narrower one in one column; widening returns to the list", () => {
  const { aside, rerender } = show({ width: 379 });
  expect(aside.className).toBe("queue grid fit");
  rerender({ width: 259 });
  expect(aside.className).toBe("queue grid fit one-col");
  rerender({ width: 260 });
  expect(aside.className).toBe("queue grid fit");
  rerender({ width: 380 });
  expect(aside.className).toBe("queue");
});

test("pauses a running queue", () => {
  const { p } = show();
  const b = btn("Pause the queue");
  expect(b.title).toBe("Pause the queue");
  expect(b.getAttribute("aria-pressed")).toBe("false");
  expect(b.querySelector("svg")).toBeTruthy();
  fireEvent.click(b);
  expect(p.call).toHaveBeenCalledWith("set_queue_paused", { project: "proj", on: true });
  expect(screen.queryByText(/^Paused: /)).toBeNull();
});

test("a proposed item in the unread set shows the blue dot, a queued one without it does not", () => {
  show({ items: [item({ id: 71, state: "proposed" }), item({ id: 72 })], unread: new Set(["q\n71"]) });
  expect(li(71).querySelector(".dot.unread")).toBeTruthy();
  expect(li(72).querySelector(".dot.unread")).toBeNull();
});

test("resumes a paused queue and says nothing new starts, not who it waits for", () => {
  const { p } = show({ paused: true, ahead: { waits: ["Other", 2] } });
  const b = btn("Resume the queue");
  expect(b.title).toBe("Resume the queue");
  expect(b.getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(b);
  expect(p.call).toHaveBeenCalledWith("set_queue_paused", { project: "proj", on: false });
  expect(screen.getByText("Paused: no new item starts. Items already working carry on.").className).toBe("muted queue-ahead");
  expect(screen.queryByText(/Waiting for Other/)).toBeNull();
});

test("says which project it waits for and how many items are ahead", () => {
  const { rerender } = show({ ahead: { waits: ["Other", 2] } });
  expect(screen.getByText("Waiting for Other: 2 items ahead").className).toBe("muted queue-ahead");
  rerender({ ahead: { waits: ["Other", 1] } });
  expect(screen.getByText("Waiting for Other: 1 item ahead")).toBeTruthy();
  rerender({ ahead: null });
  expect(screen.queryByText(/Waiting for/)).toBeNull();
});

test("says a project below the agent work line starts no item, unless it is paused", () => {
  const { rerender } = show({ ahead: "below_line" });
  expect(screen.getByText("Below the agent work line: no new item starts.").className).toBe("muted queue-ahead");
  expect(screen.queryByText(/Waiting for/)).toBeNull();
  rerender({ ahead: "below_line", paused: true });
  expect(screen.queryByText(/agent work line/)).toBeNull();
});

test("shows the error as an alert", () => {
  const { rerender } = show({ error: "It broke" });
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toBe("It broke");
  expect(alert.className).toBe("error");
  rerender({ error: null });
  expect(screen.queryByRole("alert")).toBeNull();
});

// --- sections ---

test("an empty queue has Working, Next, Overnight and Archive, with only their headings", () => {
  show();
  expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Working", "Next", "Overnight", "Archive"]);
  expect(heading("Working").className).toBe("queue-heading-working");
  expect(heading("Next").className).toBe("queue-heading-unread");
  expect(heading("Overnight").className).toBe("queue-heading-unread");
  for (const to of ["working", "next", "overnight"]) {
    expect(section(to).querySelector("ol")).toBeNull();
    expect(section(to).querySelector(".queue-fold")).toBeNull();
  }
  expect(section("working").className).toBe("queue-section");
});

test("puts each item in its section", () => {
  const items = [
    item({ id: 101, state: "review" }),
    item({ id: 102, state: "working" }),
    item({ id: 103, state: "checks" }),
    item({ id: 104, state: "queued" }),
    item({ id: 105, state: "clarify" }),
    item({ id: 106, state: "queued", overnight: true }),
    item({ id: 107, state: "working", overnight: true }),
    item({ id: 108, state: "failed" }),
  ];
  show({ items });
  expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Review", "Working", "Next", "Clarify", "Overnight", "Archive"]);
  expect(heading("Review").className).toBe("queue-heading-review");
  expect(heading("Clarify").className).toBe("queue-heading-clarify");
  const ids = (el: Element) => [...el.querySelectorAll("li")].map((l) => Number(l.dataset.id));
  expect(ids(heading("Review").closest("section")!)).toEqual([101]);
  expect(ids(section("working"))).toEqual([102, 103, 107]);
  expect(ids(section("next"))).toEqual([104, 108]);
  expect(ids(heading("Clarify").closest("section")!)).toEqual([105]);
  expect(ids(section("overnight"))).toEqual([106]);
  // Only rows without a worker take a drop, and only in Next and Overnight.
  expect(li(101).dataset.to).toBeUndefined();
  expect(li(102).dataset.to).toBeUndefined();
  expect(li(104).dataset.to).toBe("next");
  expect(li(105).dataset.to).toBeUndefined();
  expect(li(106).dataset.to).toBe("overnight");
});

test("a queued item whose worker is starting is under Working, says Starting, and cannot be dragged", () => {
  show({ items: [item({ id: 201, state: "queued", starting: true }), item({ id: 202, state: "queued", overnight: true, starting: true }), item({ id: 203, state: "queued" })] });
  const ids = (el: Element) => [...el.querySelectorAll("li")].map((l) => Number(l.dataset.id));
  expect(ids(section("working"))).toEqual([201, 202]);
  expect(ids(section("next"))).toEqual([203]);
  expect(ids(section("overnight"))).toEqual([]);
  expect(li(201).querySelector(".queue-state")!.textContent).toContain("Starting");
  expect(li(201).querySelector(".queue-state .spinner")).not.toBeNull();
  expect(li(203).querySelector(".queue-state")!.textContent).toContain("Queued");
  expect(li(201).dataset.movable).toBeUndefined();
  expect(li(201).dataset.to).toBeUndefined();
  expect(li(203).dataset.movable).toBe("true");
});

test("sets how many of the project's items are worked on at a time", () => {
  const { p, rerender } = show({ limit: [2, 4] });
  const select = screen.getByRole("combobox", { name: /^Work in Progress Limit/ }) as HTMLSelectElement;
  expect(select.closest("label")!.title).toBe("The most items of this project worked on at a time");
  expect([...select.options].map((o) => o.value)).toEqual(["0", "1", "2", "3", "4"]);
  expect([...select.options].map((o) => o.textContent)).toEqual(["0", "1", "2", "3", "4"]);
  expect(select.value).toBe("2");
  fireEvent.change(select, { target: { value: "3" } });
  expect(p.call).toHaveBeenCalledWith("set_queue_working_limit", { project: p.project, n: 3 });
  rerender({ limit: null });
  expect(screen.queryByRole("combobox", { name: /^Work in Progress Limit/ })).toBeNull();
});

// --- the limit in a narrow queue ---

// Stubs ResizeObserver so the Working heading reports `width` as soon as it is observed.
function stubWidth(width: number) {
  const disconnect = vi.fn();
  class Stub {
    constructor(private cb: (entries: { contentRect: { width: number } }[]) => void) {}
    observe = () => this.cb([{ contentRect: { width } }]);
    disconnect = disconnect;
  }
  vi.stubGlobal("ResizeObserver", Stub);
  return disconnect;
}
const limitName = { name: /^Work in Progress Limit/ };

test("in a narrow queue the working limit is a hamburger that opens a menu holding the select", () => {
  stubWidth(250);
  const { p } = show({ limit: [2, 4] });
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
  const button = btn("Work in Progress Limit");
  expect(button.title).toBe("Work in Progress Limit: 2");
  expect(button.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("true");
  fireEvent.change(screen.getByRole("combobox", limitName), { target: { value: "3" } });
  expect(p.call).toHaveBeenCalledWith("set_queue_working_limit", { project: p.project, n: 3 });
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
  expect(button.getAttribute("aria-expanded")).toBe("false");
});

test("the narrow working limit menu closes on Escape and on a press outside, and the button toggles it", () => {
  stubWidth(250);
  show({ limit: [2, 4] });
  const button = btn("Work in Progress Limit");
  fireEvent.click(button);
  fireEvent.click(button);
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
  fireEvent.click(button);
  fireEvent.keyDown(document, { key: "Escape" });
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
  fireEvent.click(button);
  fireEvent.pointerDown(screen.getByRole("combobox", limitName));
  expect(screen.getByRole("combobox", limitName)).toBeTruthy();
  fireEvent.pointerDown(document.body);
  expect(screen.queryByRole("combobox", limitName)).toBeNull();
});

test("the working limit is the select again when the queue widens, and the observer is released on unmount", () => {
  const disconnect = stubWidth(300);
  const { unmount } = show({ limit: [2, 4] });
  expect(screen.getByRole("combobox", limitName)).toBeTruthy();
  expect(screen.queryByRole("button", limitName)).toBeNull();
  unmount();
  expect(disconnect).toHaveBeenCalled();
});

// --- the archive ---

test("opening the archive folds the other sections under headings that close it", async () => {
  const { aside } = show({ items: [item({ id: 9 })], limit: [1, 2] });
  const archive = btn("Archive");
  expect(archive.getAttribute("aria-expanded")).toBe("false");
  const folds = () => [...aside.querySelectorAll<HTMLElement>(".slide.queue-fold")].map((f) => [f.dataset.open, f.hasAttribute("inert")]);
  expect(folds()).toEqual([["true", false], ["false", true]]);
  expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("list_archived_queue", expect.anything());
  expect(within(heading("Next")).queryByRole("button")).toBeNull();
  fireEvent.click(archive);
  await settle();
  expect(archive.getAttribute("aria-expanded")).toBe("true");
  expect(aside.className).toBe("queue archive-open");
  expect(folds()).toEqual([["false", true], ["true", false]]);
  expect(screen.queryByRole("combobox", { name: /^Work in Progress Limit/ })).toBeNull();
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("list_archived_queue", { project: "proj", deleted: false, search: null, offset: 0, limit: 100, untilId: null });
  fireEvent.click(btn("Next", heading("Next")));
  expect(archive.getAttribute("aria-expanded")).toBe("false");
  expect(aside.className).toBe("queue");
  expect(folds()).toEqual([["true", false], ["false", true]]);
  // Reopening keeps the archive it fetched.
  fireEvent.click(archive);
  fireEvent.click(archive);
  await settle();
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_archived_queue")).toHaveLength(1);
});

test("the archive is a list even in the grid", () => {
  const { aside } = show({ items: [item({ id: 5, state: "review" })], width: 300 });
  expect(aside.className).toBe("queue grid fit");
  fireEvent.click(btn("Archive"));
  expect(aside.className).toBe("queue archive-open");
  fireEvent.click(btn("Review", heading("Review")));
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

const archived = (over: Partial<ArchivedItem> = {}): ArchivedItem => ({
  ...item({ archived_at: "2026-01-02T00:00:00Z", worker_report: "The report" }),
  times: {} as ArchivedItem["times"],
  spawned: {},
  usage: { models: [], input: 0, output: 0, cache_read: 0, cache_write: 0, agent_secs: 0, sessions: 1 },
  times_line: "Took 5 min",
  usage_line: "1 session",
  ...over,
});

// The archive lists head (with two spawned items) and a lone item.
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
const archiveRow = (id: number) => document.querySelector<HTMLElement>(`.queue-archive [data-id="${id}"]`)!;

test("an archive row shows the item's number and title, with spawned items nested under their group's first", async () => {
  await openArchive();
  expect(archiveRow(40).textContent).toBe("T40 Head item");
  expect(archiveRow(41).textContent).toBe("T41 First spawned");
  expect(archiveRow(50).textContent).toBe("T50 Lone item");
  expect(archiveRow(40).closest("ol")!.querySelector("details")).toBeNull();
  expect(screen.queryByText(/Group of/)).toBeNull();
  expect(screen.queryByText("The report")).toBeNull();
  const spawned = archiveRow(40).closest("li")!.querySelector(".queue-archive-spawned")!;
  expect([...spawned.querySelectorAll("[data-id]")].map((e) => e.textContent)).toEqual(["T41 First spawned", "T42 Second spawned"]);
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
    expect(scroll).toHaveBeenCalledWith({ block: "center" });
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
  const { rerender } = render(<ArchivedItemView item={head} group={4} />);
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Head item");
  expect(screen.getByText("Took 5 min")).toBeTruthy();
  expect(screen.getByText("1 session")).toBeTruthy();
  expect(screen.getByText("The report")).toBeTruthy();
  expect(screen.getByText(/^Group of 4/).textContent).toBe("Group of 4: spawned 1 before the pull request and 2 after it · Group took 9 min · 3 sessions");
  rerender(<ArchivedItemView item={archived({ id: 61, worker_report: null })} group={1} />);
  expect(screen.queryByText(/Group of/)).toBeNull();
  expect(screen.getByText("No report.")).toBeTruthy();
});

// --- scrolling to an added item ---

test("scrolls to the bottom once the item the user added arrives", () => {
  const a = item();
  const { aside, rerender } = show({ items: [a] });
  let top = 0;
  Object.defineProperty(aside, "scrollTop", { get: () => top, set: (v) => (top = v), configurable: true });
  Object.defineProperty(aside, "scrollHeight", { value: 500, configurable: true });
  // A new item that the user did not add does not scroll.
  const b = item();
  rerender({ items: [a, b] });
  expect(top).toBe(0);
  rerender({ items: [a, b], added: 1 });
  expect(top).toBe(0);
  rerender({ items: [a, b, item()], added: 1 });
  expect(top).toBe(500);
  top = 7;
  rerender({ items: [a, b, item(), item()], added: 1 });
  expect(top).toBe(7);
});

// --- rows ---

test("a queued row shows its number, state, menus and brief", () => {
  const q = item({ id: 12, description: "Fix it", model: "opus", size: "small" });
  const { p } = show({ items: [q], personas: [{ name: "dev", description: "", model: "", tools: "", body: "", role: "" }] });
  const row = li(12);
  expect(row.className).toBe("queue-item queued movable");
  expect(row.dataset.movable).toBe("true");
  expect(row.querySelector(".queue-state")!.textContent).toBe("T12 Queued");
  expect(within(row).getByRole("combobox", { name: "Model" })).toBeTruthy();
  expect(within(row).getByRole("combobox", { name: "Persona" })).toBeTruthy();
  expect(within(row).getByRole("combobox", { name: "Size" })).toBeTruthy();
  expect(row.querySelector(".queue-blocked")).toBeNull();
  fireEvent.click(btn("Ticket", row));
  expect(p.onOpen).toHaveBeenLastCalledWith(12, true);
  const title = btn("Fix it", row);
  expect(title.className).toBe("queue-title");
  expect(row.title).toBe("Show the ticket");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenCalledTimes(2);
  expect(p.onOpen).toHaveBeenLastCalledWith(12, true);
});

// An item marked overnight after it stopped or failed, or one whose triage failed or that a worker proposed, waits in
// Overnight without a worker: its model, persona and size can still be changed there.
const OVERNIGHT_WAITING = ["stopped", "work_failed", "failed", "proposed"] as const;
const devPersona = [{ name: "dev", description: "", model: "", tools: "", body: "", role: "" }];

const changeMenus = (el: HTMLElement) => {
  fireEvent.change(within(el).getByRole("combobox", { name: "Model" }), { target: { value: "haiku" } });
  fireEvent.change(within(el).getByRole("combobox", { name: "Persona" }), { target: { value: "dev" } });
  fireEvent.change(within(el).getByRole("combobox", { name: "Size" }), { target: { value: "large" } });
};
const menuCalls = (id: number) => [
  ["set_queue_item", { id, field: "model", value: "haiku" }],
  ["set_queue_item", { id, field: "persona", value: "dev" }],
  ["set_queue_item", { id, field: "size", value: "large" }],
];

test.each(OVERNIGHT_WAITING)("a %s row in Overnight has the model, persona and size menus", (state) => {
  const { p } = show({ items: [item({ id: 40, state, overnight: true, size: "small" })], personas: devPersona });
  expect(li(40).closest("section")!.dataset.to).toBe("overnight");
  changeMenus(li(40));
  expect(vi.mocked(p.call).mock.calls).toEqual(menuCalls(40));
});

test.each(OVERNIGHT_WAITING)("a %s row in Next has no menus", (state) => {
  show({ items: [item({ id: 41, state })] });
  expect(within(li(41)).queryByRole("combobox")).toBeNull();
});

test("a triaging row in Overnight has no menus, as its triager is still choosing them", () => {
  show({ items: [item({ id: 42, state: "triaging", overnight: true })] });
  expect(within(li(42)).queryByRole("combobox")).toBeNull();
});

test.each(OVERNIGHT_WAITING)("the brief of a %s item has the menus in Overnight and none in Next", (state) => {
  const call = vi.fn(async (_cmd: string, _args: Record<string, unknown>) => true);
  const view = (overnight: boolean) => (
    <BriefView item={item({ id: 43, state, overnight, size: "small" })} error={null} personas={devPersona} projects={[]} call={call} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { container, rerender } = render(view(true));
  changeMenus(container.querySelector(".queue-badges")!);
  expect(call.mock.calls.filter(([cmd]) => cmd === "set_queue_item")).toEqual(menuCalls(43));
  rerender(view(false));
  expect(container.querySelector(".queue-badges")).toBeNull();
});

test("a queued row waiting for running items says which", () => {
  const w1 = item({ id: 1, state: "working", description: "One" });
  const w2 = item({ id: 2, state: "working", text: "Two\nrest" });
  const done = item({ id: 3, state: "checks" });
  const q = item({ id: 4, overlaps: [1, 2, 3] });
  const free = item({ id: 5, overlaps: [3] });
  show({ items: [w1, w2, done, q, free] });
  const blocked = li(4).querySelector<HTMLElement>(".queue-blocked")!;
  expect(blocked.title).toBe("Waiting for 1: One; 2: Two");
  expect(blocked.getAttribute("aria-label")).toBe("Waiting for 1: One; 2: Two");
  expect(blocked.getAttribute("role")).toBe("img");
  expect(blocked.textContent).toBe("⏳");
  expect(li(5).querySelector(".queue-blocked")).toBeNull();
});

test("a hold row has the menus and a brief button and is not movable", () => {
  const { p } = show({ items: [item({ id: 6, state: "hold", text: "" })] });
  const row = li(6);
  expect(row.className).toBe("queue-item hold");
  expect(row.dataset.movable).toBeUndefined();
  expect(row.querySelector(".queue-state")!.textContent).toBe("T6 Changing");
  expect(within(row).getByRole("combobox", { name: "Model" })).toBeTruthy();
  fireEvent.click(btn("Ticket", row));
  expect(p.onOpen).toHaveBeenLastCalledWith(6, true);
  expect(btn("Images only", row)).toBeTruthy();
});

test("the Next and Overnight headings show a panda while one of their items waits for memory, and no row does", () => {
  show({ items: [item({ id: 1, waiting: "Memory is short" }), item({ id: 2, waiting: "all 4 in use", overnight: true })] });
  const panda = section("next").querySelector("h3 svg.sad-panda")!;
  expect(panda.getAttribute("data-mark")).toBe("memory");
  expect(panda.getAttribute("aria-label")).toBe("Memory is short");
  expect(panda.querySelector("title")!.textContent).toBe("Memory is short");
  expect(li(1).querySelector(".sad-panda")).toBeNull();
  // A wait for a working tree marks neither Overnight's heading nor its row.
  expect(section("overnight").querySelector(".sad-panda")).toBeNull();
  expect(li(2).querySelector(".sad-panda")).toBeNull();
});

test("Overnight's heading shows the memory panda for its own items, and the full limits stay on Next", () => {
  show({ items: [item({ id: 1, waiting: "Memory is short", overnight: true })], full: { agents: [4, 4], wip: null, trees: null } });
  expect(pandas()).toEqual([["robot", "All 4 workers busy"]]);
  const overnight = Array.from(section("overnight").querySelectorAll("h3 svg.sad-panda"), (s) => s.getAttribute("data-mark"));
  expect(overnight).toEqual(["memory"]);
});

test("the Next heading shows the memory panda after the full limits' pandas", () => {
  show({ items: [item({ waiting: "Memory is short" })], full: { agents: null, wip: null, trees: [4, 4] } });
  expect(pandas()).toEqual([
    ["folder", "All 4 working trees in use"],
    ["memory", "Memory is short"],
  ]);
});

test("the state line marks what waits, what is unread and the item's kind, and no panda where it waits for a tree", () => {
  const items = [
    item({ id: 1, agent_asking: true, waiting: "all 4 in use", category: "bug", overnight: true }),
    item({ id: 2, state: "clarify", category: "feature" }),
    item({ id: 3, category: "chore", paused: true }),
  ];
  show({ items, unread: new Set(["q\n2"]) });
  const s1 = li(1).querySelector(".queue-state")!;
  expect(s1.querySelector(".dot")).toBeNull();
  expect(li(1).querySelector('.gutter > [aria-label="Waiting for you"]')!.className).toBe("dot");
  expect(li(1).querySelector('[aria-label="Unread"]')).toBeNull();
  expect(li(1).className).toBe("has-orb queue-item queued movable");
  expect(s1.querySelector(".sad-panda")).toBeNull();
  expect(s1.querySelector(".kind-bug")!.textContent).toBe("Bug");
  expect(s1.querySelector(".kind-overnight")!.textContent).toBe("Overnight");
  expect(s1.textContent).toBe("T1 QueuedBugOvernight");
  const s2 = li(2).querySelector(".queue-state")!;
  expect(li(2).querySelector('.gutter > [aria-label="Waiting for you"]')).toBeTruthy();
  expect(li(2).querySelector('.gutter > [aria-label="Unread"]')!.className).toBe("dot unread");
  expect(s2.querySelector(".kind-feature")!.textContent).toBe("Feature");
  expect(s2.querySelector(".sad-panda")).toBeNull();
  const s3 = li(3).querySelector(".queue-state")!;
  expect(li(3).querySelector(".dot")).toBeNull();
  expect(s3.textContent).toBe("T3 QueuedChorePaused");
  expect(s3.querySelector(".kind-paused")!.textContent).toBe("Paused");
  expect(li(3).className).toBe("queue-item queued paused movable");
});

test("a triaging row spins and says what the triager does", () => {
  show({ items: [item({ id: 1, state: "triaging", step: "Reading" }), item({ id: 2, state: "triaging" })] });
  const s1 = li(1).querySelector(".queue-state")!;
  expect(s1.querySelector(".spinner")!.getAttribute("aria-hidden")).toBe("true");
  expect(s1.querySelector(".queue-step")!.textContent).toBe(": Reading");
  expect(s1.textContent).toBe("T1 Triaging: Reading");
  expect(li(2).querySelector(".queue-step")).toBeNull();
  expect(li(2).className).toBe("queue-item triaging movable");
  // Triaging rows are neither queued nor hold: the state line and the links, no menus.
  expect(within(li(2)).queryByRole("combobox")).toBeNull();
  expect(li(2).querySelector(".queue-meta > .queue-lead > .queue-state")).toBeTruthy();
});

test("marks Fable's rows and the open one", () => {
  show({ items: [item({ id: 1, model: "fable" }), item({ id: 2, model: "opus" })], open: 2 });
  expect(li(1).className).toBe("queue-item queued fable movable");
  expect(li(2).className).toBe("queue-item queued movable open");
});

test("a working row shows its badges and opens its brief, agent and pull request", () => {
  const w = item({ id: 7, state: "working", model: "opus", persona: "dev", size: "large", description: "Build" });
  const { p } = show({ items: [w] });
  const row = li(7);
  expect(row.className).toBe("queue-item working");
  expect(row.dataset.movable).toBeUndefined();
  const badges = [...row.querySelectorAll(".queue-lead .queue-badge")];
  expect(badges.map((b) => [b.textContent, b.className])).toEqual([
    ["opus", "queue-badge model"],
    ["dev", "queue-badge"],
    ["large", "queue-badge"],
  ]);
  expect(within(row).queryByRole("combobox")).toBeNull();
  fireEvent.click(btn("Ticket", row));
  expect(p.onOpen).toHaveBeenLastCalledWith(7, true);
  fireEvent.click(btn("Agent", row));
  expect(p.onOpen).toHaveBeenLastCalledWith(7);
  expect((btn("PR", row) as HTMLButtonElement).disabled).toBe(true);
  const title = btn("Build", row);
  expect(title.closest("li")!.title).toBe("Show the agent");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenCalledTimes(3);
  expect(p.onOpen).toHaveBeenLastCalledWith(7);
});

const enabled = (name: string, row: HTMLElement) => !(btn(name, row) as HTMLButtonElement).disabled;
const orbed = (row: HTMLElement) => [...row.querySelectorAll<HTMLButtonElement>("button.queue-brief")].filter((b) => b.querySelector(".link-orb:not(.spare)")).map((b) => b.textContent);

test("a queued row has Brief with the orb, and Agent and PR disabled", () => {
  show({ items: [item({ id: 20, state: "queued" })] });
  const row = li(20);
  expect([...row.querySelectorAll("button.queue-brief")].map((b) => b.textContent)).toEqual(["Ticket", "Agent", "PR"]);
  expect([enabled("Ticket", row), enabled("Agent", row), enabled("PR", row)]).toEqual([true, false, false]);
  expect(orbed(row)).toEqual(["Ticket"]);
  expect(btn("Ticket", row).getAttribute("aria-current")).toBe("true");
  expect(btn("Agent", row).getAttribute("aria-current")).toBeNull();
});

test("every link has an orb slot before its icon, filled on the target only, and the links are the card's last child", () => {
  show({ items: [item({ id: 20, state: "queued" })] });
  const row = li(20);
  const buttons = [...row.querySelectorAll("button.queue-brief")];
  expect(buttons.map((b) => b.firstElementChild!.className)).toEqual(["link-orb", "link-orb spare", "link-orb spare"]);
  expect(buttons.map((b) => b.children[1].tagName)).toEqual(["svg", "svg", "svg"]);
  expect(row.lastElementChild!.classList.contains("queue-links")).toBe(true);
  expect(row.querySelector(".queue-body .queue-links")).toBeNull();
});

test("a working row has the orb on Agent", () => {
  show({ items: [item({ id: 21, state: "working" })] });
  expect(orbed(li(21))).toEqual(["Agent"]);
  expect(enabled("Agent", li(21))).toBe(true);
});

test("a review row with a pull request has the orb on PR #n", () => {
  show({ items: [item({ id: 22, state: "review", pr_number: 9, pr_folder: "/r" })] });
  expect(orbed(li(22))).toEqual(["PR #9"]);
  expect(enabled("PR #9", li(22))).toBe(true);
});

test("a review row without a pull request has the orb on Brief", () => {
  show({ items: [item({ id: 25, state: "review" })] });
  expect(orbed(li(25))).toEqual(["Ticket"]);
});

test("a triaging or failed row has all three buttons, with Brief disabled", () => {
  show({ items: [item({ id: 23, state: "triaging" }), item({ id: 24, state: "failed" })] });
  for (const id of [23, 24]) {
    expect([...li(id).querySelectorAll("button.queue-brief")].map((b) => b.textContent)).toEqual(["Ticket", "Agent", "PR"]);
    expect([enabled("Ticket", li(id)), enabled("Agent", li(id)), enabled("PR", li(id))]).toEqual([false, false, false]);
  }
});

test("a clarify row enables Agent, and a button click does not open the card", () => {
  const { p } = show({ items: [item({ id: 26, state: "clarify" })] });
  fireEvent.click(btn("Agent", li(26)));
  expect(p.onOpen).toHaveBeenCalledTimes(1);
  expect(p.onOpen).toHaveBeenLastCalledWith(26);
});

test("a working row without badges shows none", () => {
  show({ items: [item({ id: 7, state: "working" })] });
  expect(li(7).querySelectorAll(".queue-lead .queue-badge")).toHaveLength(0);
});

test("a pull request on this Mac opens in Harness", () => {
  const w = item({ id: 8, state: "checks", pr_number: 42, pr_folder: "/repo", pr_url: "https://x/42", description: "PR item" });
  const { p } = show({ items: [w] });
  const row = li(8);
  expect(row.querySelector(".queue-state")!.textContent).toBe("T8 Checks running");
  fireEvent.click(btn("PR #42", row));
  expect(p.onPr).toHaveBeenLastCalledWith(42, "/repo");
  const title = btn("PR item", row);
  expect(title.closest("li")!.title).toBe("Show the pull request");
  fireEvent.click(title);
  expect(p.onPr).toHaveBeenCalledTimes(2);
  expect(p.onOpen).not.toHaveBeenCalled();
  expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("open_url", expect.anything());
});

test("a working row with a pull request opens its agent, and the PR button opens the pull request", () => {
  const { p } = show({ items: [item({ id: 11, state: "working", pr_number: 45, pr_folder: "/repo", description: "Busy" })] });
  const title = btn("Busy", li(11));
  expect(title.closest("li")!.title).toBe("Show the agent");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenLastCalledWith(11);
  expect(p.onPr).not.toHaveBeenCalled();
  fireEvent.click(btn("PR #45", li(11)));
  expect(p.onPr).toHaveBeenLastCalledWith(45, "/repo");
});

test("a checks row without a pull request opens its agent", () => {
  const { p } = show({ items: [item({ id: 12, state: "checks", description: "Pushing" })] });
  const title = btn("Pushing", li(12));
  expect(title.closest("li")!.title).toBe("Show the agent");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenLastCalledWith(12);
});

test("a clarify row opens its conversation", () => {
  const { p } = show({ items: [item({ id: 13, state: "clarify", description: "Unclear" })] });
  const title = btn("Unclear", li(13));
  expect(title.closest("li")!.title).toBe("Show the conversation");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenCalledTimes(1);
  expect(p.onOpen).toHaveBeenLastCalledWith(13);
});

test("a waiting-to-merge row opens its pull request, or the browser when its repository is not a project folder", () => {
  const { p } = show({
    items: [
      item({ id: 14, state: "review", pr_number: 46, pr_folder: "/repo", pr_url: "https://x/46", description: "Merge me" }),
      item({ id: 15, state: "review", pr_number: 47, pr_url: "https://x/47", description: "Elsewhere" }),
      item({ id: 16, state: "review", description: "No PR" }),
    ],
  });
  expect(li(14).title).toBe("Show the pull request");
  fireEvent.click(btn("Merge me", li(14)));
  expect(p.onPr).toHaveBeenLastCalledWith(46, "/repo");
  expect(p.onOpen).not.toHaveBeenCalled();
  fireEvent.click(btn("Elsewhere", li(15)));
  expect(p.onPr).toHaveBeenCalledTimes(1);
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("open_url", { url: "https://x/47" });
  expect(li(16).title).toBe("Show the ticket");
  fireEvent.click(btn("No PR", li(16)));
  expect(p.onOpen).toHaveBeenLastCalledWith(16, true);
});

test("a pull request elsewhere opens in the browser, and one with neither does nothing", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "open_url") throw new Error("no");
    return quiet(cmd);
  });
  const { p } = show({ items: [item({ id: 9, state: "working", pr_number: 43, pr_url: "https://x/43" }), item({ id: 10, state: "working", pr_number: 44 })] });
  fireEvent.click(btn("PR #43", li(9)));
  await settle();
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("open_url", { url: "https://x/43" });
  fireEvent.click(btn("PR #44", li(10)));
  await settle();
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_url")).toHaveLength(1);
  expect(p.onPr).not.toHaveBeenCalled();
});

test("a robot marks items Fable added and pull requests the judge lets merge", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) =>
    cmd === "pr_verdicts"
      ? [
          { folder: "/r", number: 1, head: "h", yes: true, reason: "small" },
          { folder: "/r", number: 2, head: "h", yes: false, reason: "no" },
          { folder: "/other", number: 3, head: "h", yes: true, reason: "x" },
        ]
      : undefined,
  );
  show({
    items: [
      item({ id: 1, state: "review", pr_number: 1, pr_folder: "/r", added_by: "cleanup" }),
      item({ id: 2, state: "review", pr_number: 2, pr_folder: "/r" }),
      item({ id: 3, state: "review", pr_number: 3, pr_folder: "/r" }),
      item({ id: 4, state: "review", pr_number: 1, pr_folder: "/r" }),
      item({ id: 5, added_by: "cleanup" }),
    ],
  });
  await settle();
  const robot = (id: number) => li(id).querySelector<HTMLElement>(".queue-title .robot-head");
  expect(robot(1)!.title).toBe("Added by Fable. Would merge by itself: small");
  expect(robot(2)).toBeNull();
  expect(robot(3)).toBeNull();
  expect(robot(4)!.title).toBe("Would merge by itself: small");
  expect(robot(5)!.title).toBe("Added by Fable");
  expect(li(4).querySelector(".queue-title")!.textContent).toBe("🤖Do the thing");
});

test("a 🔥 before the title marks only the items the triager judged safe to merge by themselves", () => {
  const { rerender } = show({
    items: [item({ id: 1, automerge: true, automerge_reason: "Pure function with tests" }), item({ id: 2, automerge: true }), item({ id: 3 })],
  });
  const flame = (id: number) => li(id).querySelector<HTMLElement>(".automerge");
  expect(flame(1)!.title).toBe("Pure function with tests");
  expect(flame(1)!.getAttribute("aria-label")).toBe("Auto-mergeable");
  expect(li(1).querySelector(".queue-title")!.textContent).toBe("🔥Do the thing");
  expect(flame(2)!.title).toBe("Safe to merge automatically after deklonk");
  expect(flame(3)).toBeNull();
  // The grid's tiles show it too.
  rerender({ phone: true });
  expect(li(1).textContent).toBe("T1 🔥Do the thing");
  expect(flame(3)).toBeNull();
});

test("a failed triage shows why and retries or deletes", () => {
  const f = item({ id: 11, state: "failed", error: "Bad brief" });
  const { p } = show({ items: [f, item({ id: 12, state: "failed" })] });
  const row = li(11);
  expect(row.className).toBe("queue-item failed movable");
  expect(row.querySelector(".queue-state")!.textContent).toBe("T11 Triage failed");
  expect(row.querySelector("p.error")!.textContent).toBe("Bad brief");
  fireEvent.click(btn("Retry", row));
  expect(p.call).toHaveBeenLastCalledWith("retry_queue_item", { id: 11 });
  fireEvent.click(btn("Delete", row));
  expect(p.onDelete).toHaveBeenLastCalledWith(f);
  expect(li(12).querySelector("p.error")).toBeNull();
  expect(btn("Retry", li(12))).toBeTruthy();
});

test("a proposed item is added or discarded", () => {
  const { p } = show({ items: [item({ id: 13, state: "proposed" })] });
  const row = li(13);
  expect(row.className).toBe("queue-item proposed");
  expect(row.querySelector(".queue-state")!.textContent).toBe("T13 Proposed");
  fireEvent.click(btn("Add", row));
  expect(p.call).toHaveBeenLastCalledWith("confirm_queue_item", { id: 13 });
  fireEvent.click(btn("Discard", row));
  expect(p.call).toHaveBeenLastCalledWith("delete_queue_item", { id: 13 });
});

test("failed and stopped work retries or deletes; only failed work shows its error", () => {
  const wf = item({ id: 14, state: "work_failed", error: "Crashed" });
  const st = item({ id: 15, state: "stopped", error: "Old" });
  const { p } = show({ items: [wf, st, item({ id: 16, state: "work_failed" })] });
  expect(li(14).querySelector(".queue-state")!.textContent).toBe("T14 Work failed");
  expect(li(14).querySelector("p.error")!.textContent).toBe("Crashed");
  expect(li(15).querySelector(".queue-state")!.textContent).toBe("T15 Stopped");
  expect(li(15).querySelector("p.error")).toBeNull();
  expect(li(16).querySelector("p.error")).toBeNull();
  fireEvent.click(btn("Retry", li(14)));
  expect(p.call).toHaveBeenLastCalledWith("retry_work", { id: 14 });
  fireEvent.click(btn("Delete", li(15)));
  expect(p.onDelete).toHaveBeenLastCalledWith(st);
  fireEvent.click(btn("Retry", li(15)));
  expect(p.call).toHaveBeenLastCalledWith("retry_work", { id: 15 });
  expect(li(14).className).toBe("queue-item work_failed");
});

test("a desktop row has no move buttons", () => {
  show({ items: [item({ id: 33 })] });
  expect(screen.queryByRole("button", { name: "Move to top" })).toBeNull();
});

// --- tiles ---

test("a tile shows the title, its marks in the hover text, and opens like the row", () => {
  const items = [
    item({ id: 41, agent_asking: true, category: "bug", model: "opus", persona: "dev", size: "small", description: "Tile one", waiting: "busy" }),
    item({ id: 42, state: "clarify" }),
    item({ id: 43, state: "review", pr_number: 5, pr_folder: "/r" }),
    item({ id: 44, state: "working" }),
    item({ id: 45, model: "fable" }),
  ];
  const { p } = show({ items, unread: new Set(["q\n42"]), width: 300 });
  const t1 = li(41);
  expect(t1.title).toBe("T41, Waiting for you, Queued, Bug, opus, dev, small");
  expect(t1.textContent).toBe("T41 Tile one");
  expect(t1.querySelector(".sad-panda")).toBeNull();
  expect(t1.querySelector('.dot[aria-label="Waiting for you"]')).toBeTruthy();
  expect(t1.querySelector(".queue-state")).toBeNull();
  expect(t1.dataset.to).toBe("next");
  expect(t1.dataset.movable).toBe("true");
  expect(t1.className).toBe("has-orb queue-item queued movable");
  const t2 = li(42);
  expect(t2.title).toBe("T42, Waiting for you, Unread, Questions for you");
  expect(t2.querySelector(".dot.unread")).toBeTruthy();
  expect(t2.querySelector(".sad-panda")).toBeNull();
  fireEvent.click(t2);
  expect(p.onOpen).toHaveBeenLastCalledWith(42);
  expect(li(45).title).toBe("T45, Queued, fable");
  expect(li(45).querySelector(".dot")).toBeNull();
  expect(li(43).dataset.to).toBeUndefined();
  fireEvent.click(t1);
  expect(p.onOpen).toHaveBeenLastCalledWith(41, true);
  fireEvent.click(li(43));
  expect(p.onPr).toHaveBeenLastCalledWith(5, "/r");
  fireEvent.click(li(44));
  expect(p.onOpen).toHaveBeenLastCalledWith(44);
});

// --- dragging ---

// jsdom lays nothing out: the element under the pointer is whatever the test says.
const under = (el: Element | null) => (document.elementFromPoint = vi.fn(() => el));
const capture = vi.fn();
const down = (el: Element, over: Partial<PointerEventInit> = {}) => fireEvent.pointerDown(el, { button: 0, pointerType: "mouse", clientX: 10, clientY: 10, pointerId: 1, ...over });
const moveTo = (aside: Element, x: number, y: number, buttons = 1) => fireEvent.pointerMove(aside, { clientX: x, clientY: y, buttons, pointerId: 1 });
const up = (aside: Element) => fireEvent.pointerUp(aside, { pointerId: 1 });
beforeEach(() => {
  HTMLElement.prototype.setPointerCapture = capture;
});

const dragSetup = (over: Partial<Props> = {}) => {
  const items = [item({ id: 51, description: "A" }), item({ id: 52, description: "B" }), item({ id: 53, description: "C", overnight: true }), item({ id: 54, state: "working" }), item({ id: 55, state: "failed" })];
  return { items, ...show({ items, ...over }) };
};

test("dragging a row onto another moves it before that row", () => {
  const { aside, p } = dragSetup();
  under(li(51));
  down(li(52).querySelector(".queue-title")!);
  moveTo(aside, 12, 13);
  expect(document.elementFromPoint).not.toHaveBeenCalled();
  expect(li(52).className).not.toContain("dragging");
  moveTo(aside, 10, 20);
  expect(capture).toHaveBeenCalledTimes(1);
  expect(document.elementFromPoint).toHaveBeenLastCalledWith(10, 20);
  expect(li(52).className).toBe("queue-item queued movable dragging");
  expect(li(51).className).toBe("queue-item queued movable drop");
  expect(section("next").className).toBe("queue-section");
  moveTo(aside, 10, 25);
  expect(capture).toHaveBeenCalledTimes(1);
  expect(requestAnimationFrame).toHaveBeenCalledTimes(1);
  up(aside);
  expect(p.call).toHaveBeenCalledTimes(1);
  expect(p.call).toHaveBeenCalledWith("move_queue_item", { id: 52, before: 51 });
  expect(li(52).className).toBe("queue-item queued movable");
  expect(cancelAnimationFrame).toHaveBeenCalled();
});

test("a drag starts once the pointer goes 5 px in either direction", () => {
  const { aside } = dragSetup();
  under(li(51));
  down(li(52));
  moveTo(aside, 14, 14);
  expect(li(52).className).not.toContain("dragging");
  moveTo(aside, 15, 10);
  expect(li(52).className).toContain("dragging");
  fireEvent.pointerCancel(aside);
  expect(li(52).className).not.toContain("dragging");
  down(li(52));
  moveTo(aside, 10, 5);
  expect(li(52).className).toContain("dragging");
});

test("dropping a row on itself moves nothing", () => {
  const { aside, p } = dragSetup();
  under(li(52));
  down(li(52));
  moveTo(aside, 10, 30);
  expect(li(52).className).toBe("queue-item queued movable dragging");
  up(aside);
  expect(p.call).not.toHaveBeenCalled();
});

test("dropping on Working starts the item, unless its triage failed", () => {
  const { aside, p } = dragSetup();
  under(section("working"));
  down(li(51));
  moveTo(aside, 10, 30);
  expect(section("working").className).toBe("queue-section drop");
  up(aside);
  expect(p.call).toHaveBeenCalledTimes(1);
  expect(p.call).toHaveBeenCalledWith("start_queue_item", { id: 51 });
  down(li(55));
  moveTo(aside, 10, 30);
  up(aside);
  expect(p.call).toHaveBeenCalledTimes(1);
});

test("dropping into Overnight marks the item overnight, and back into Next unmarks it", async () => {
  const { aside, p } = dragSetup();
  under(section("overnight"));
  down(li(51));
  moveTo(aside, 10, 30);
  expect(section("overnight").className).toBe("queue-section drop");
  expect(section("next").className).toBe("queue-section");
  await act(async () => void up(aside));
  expect(vi.mocked(p.call).mock.calls).toEqual([
    ["set_queue_item_overnight", { id: 51, on: true }],
    ["move_queue_item", { id: 51, before: null }],
  ]);
  vi.mocked(p.call).mockClear();
  under(section("next"));
  down(li(53));
  moveTo(aside, 10, 30);
  expect(section("next").className).toBe("queue-section drop");
  await act(async () => void up(aside));
  expect(vi.mocked(p.call).mock.calls).toEqual([
    ["set_queue_item_overnight", { id: 53, on: false }],
    ["move_queue_item", { id: 53, before: null }],
  ]);
  vi.mocked(p.call).mockClear();
  // Within its own section it only moves.
  under(section("next"));
  down(li(51));
  moveTo(aside, 10, 30);
  await act(async () => void up(aside));
  expect(vi.mocked(p.call).mock.calls).toEqual([["move_queue_item", { id: 51, before: null }]]);
  vi.mocked(p.call).mockClear();
  under(section("overnight"));
  down(li(53));
  moveTo(aside, 10, 30);
  await act(async () => void up(aside));
  expect(vi.mocked(p.call).mock.calls).toEqual([["move_queue_item", { id: 53, before: null }]]);
});

test("a row in Next shows the drop on the row, not the section", () => {
  const { aside } = dragSetup();
  under(li(51));
  down(li(52));
  moveTo(aside, 10, 30);
  expect(section("next").className).toBe("queue-section");
  under(li(53));
  moveTo(aside, 10, 31);
  expect(section("overnight").className).toBe("queue-section");
  expect(li(53).className).toBe("queue-item queued movable drop");
});

test("dropping outside any section, or with nothing under the pointer, does nothing", () => {
  const { aside, p } = dragSetup();
  under(document.querySelector(".queue-head"));
  down(li(51));
  moveTo(aside, 10, 30);
  up(aside);
  under(null);
  down(li(51));
  moveTo(aside, 10, 30);
  up(aside);
  expect(p.call).not.toHaveBeenCalled();
});

test("a row under the pointer that takes no drop counts as its section", () => {
  const { aside, p } = dragSetup();
  under(li(54));
  down(li(51));
  moveTo(aside, 10, 30);
  expect(section("working").className).toBe("queue-section drop");
  up(aside);
  expect(p.call).toHaveBeenCalledWith("start_queue_item", { id: 51 });
});

test("only a left mouse press on a movable row, outside menus and links, starts a drag", () => {
  const { aside, p } = dragSetup();
  under(li(51));
  const tries: [Element, Partial<PointerEventInit>][] = [
    [li(52), { button: 2 }],
    [li(52), { pointerType: "touch" }],
    [li(54), {}],
    [li(52).querySelector("select")!, {}],
    [aside.querySelector(".queue-head")!, {}],
  ];
  for (const [el, over] of tries) {
    down(el, over);
    moveTo(aside, 10, 40);
    expect(document.querySelector(".dragging")).toBeNull();
    up(aside);
  }
  expect(p.call).not.toHaveBeenCalled();
  // A move without a press first does nothing.
  moveTo(aside, 50, 50);
  expect(document.querySelector(".dragging")).toBeNull();
});

test("a press released outside the queue ends the drag on the next move", () => {
  const { aside, p } = dragSetup();
  under(li(51));
  down(li(52));
  moveTo(aside, 10, 40, 0);
  expect(document.querySelector(".dragging")).toBeNull();
  moveTo(aside, 10, 50);
  expect(document.querySelector(".dragging")).toBeNull();
  up(aside);
  expect(p.call).not.toHaveBeenCalled();
});

test("the click that ends a drag does not open the item; the next one does", async () => {
  vi.useFakeTimers();
  try {
    const { aside, p } = dragSetup();
    under(li(51));
    const title = btn("B", li(52));
    down(title);
    moveTo(aside, 10, 40);
    up(aside);
    fireEvent.click(title);
    expect(p.onOpen).not.toHaveBeenCalled();
    act(() => vi.runAllTimers());
    fireEvent.click(title);
    expect(p.onOpen).toHaveBeenCalledWith(52, true);
    // A press without a drag is a click.
    down(title);
    up(aside);
    fireEvent.click(title);
    expect(p.onOpen).toHaveBeenCalledTimes(2);
  } finally {
    vi.useRealTimers();
  }
});

// The pane scrolls while the pointer is within 40 px of its top or bottom edge, faster the nearer.
const box = (aside: HTMLElement, height: number) => {
  let top = 0;
  Object.defineProperty(aside, "scrollTop", { get: () => top, set: (v) => (top = Math.max(0, Math.min(v, height))), configurable: true });
  aside.getBoundingClientRect = () => ({ top: 100, bottom: 300, left: 0, right: 200, width: 200, height: 200, x: 0, y: 100, toJSON() {} });
  return () => top;
};
const frame = () => act(() => frames.shift()!(0));

test("the pane scrolls down near its bottom edge and keeps the drop under the pointer", () => {
  const { aside } = dragSetup();
  const top = box(aside, 1000);
  under(li(51));
  down(li(52));
  moveTo(aside, 10, 290);
  expect(frames).toHaveLength(1);
  frame();
  expect(top()).toBe(11.25); // 10 px from the edge: (30 / 40) * 15
  expect(document.elementFromPoint).toHaveBeenLastCalledWith(10, 290);
  expect(frames).toHaveLength(1);
  moveTo(aside, 10, 400);
  frame();
  expect(top()).toBe(26.25); // past the edge: the full 15 px
  expect(document.elementFromPoint).toHaveBeenLastCalledWith(10, 299);
  frame();
  expect(top()).toBe(41.25);
});

test("the pane scrolls up near its top edge", () => {
  const { aside } = dragSetup();
  const top = box(aside, 1000);
  aside.scrollTop = 100;
  under(li(51));
  down(li(52));
  moveTo(aside, 10, 120);
  frame();
  expect(top()).toBe(92.5); // 20 px from the edge: (20 / 40) * 15 up
  moveTo(aside, 10, 50);
  frame();
  expect(top()).toBe(77.5);
  expect(document.elementFromPoint).toHaveBeenLastCalledWith(10, 101);
});

test("the pane stops scrolling away from the edges, at the end, and once the drag ends", () => {
  const { aside } = dragSetup();
  const top = box(aside, 10);
  under(li(51));
  down(li(52));
  // 40 px from the edge is outside it.
  moveTo(aside, 10, 260);
  frame();
  expect(top()).toBe(0);
  expect(frames).toHaveLength(0);
  // A new frame starts once the last one stopped.
  moveTo(aside, 10, 299);
  expect(frames).toHaveLength(1);
  frame();
  expect(top()).toBe(10);
  expect(frames).toHaveLength(1);
  frame(); // at the end: the pane does not move, so the frames stop
  expect(top()).toBe(10);
  expect(frames).toHaveLength(0);
  moveTo(aside, 10, 299.5);
  expect(frames).toHaveLength(1);
  up(aside);
  aside.scrollTop = 0;
  frame();
  expect(top()).toBe(0);
  expect(frames).toHaveLength(0);
});

test("unmounting stops the scrolling frame", () => {
  const { unmount } = show();
  unmount();
  expect(cancelAnimationFrame).toHaveBeenCalled();
});

test("an item waiting on its checks is marked done or failed, or sent back to the queue", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "queue_history" ? [] : cmd === "queue_brief" ? "" : undefined));
  const call = vi.fn(async () => true);
  const brief = (state: QueueItem["state"]) => (
    <BriefView item={item({ id: 31, state })} error={null} personas={null} projects={[]} call={call} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { rerender } = render(brief("checks"));
  await settle();
  for (const [name, to] of [["Mark done", "done"], ["Mark failed", "failed"], ["Back to queue", "queued"]]) {
    fireEvent.click(btn(name));
    expect(call).toHaveBeenLastCalledWith("leave_checks", { id: 31, to });
  }
  rerender(brief("working"));
  for (const name of ["Mark done", "Mark failed", "Back to queue"]) expect(screen.queryByRole("button", { name })).toBeNull();
});

test("Request changes on a queued item holds it, and the note goes to the triager or the item goes back", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "queue_history" ? [] : cmd === "queue_brief" ? "A brief" : undefined));
  let done: (ok: boolean) => void = () => {};
  const call = vi.fn(async (cmd: string) => (cmd === "revise_queue_item" ? new Promise<boolean>((r) => (done = r)) : true));
  const brief = (state: QueueItem["state"]) => (
    <BriefView item={item({ id: 34, state })} error={null} personas={null} projects={[]} call={call} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { rerender } = render(brief("queued"));
  await settle();
  fireEvent.click(btn("Request changes"));
  expect(call).toHaveBeenLastCalledWith("hold_queue_item", { id: 34 });
  rerender(brief("hold"));
  await settle();
  expect(screen.queryByRole("button", { name: "Request changes" })).toBeNull();
  expect((btn("Send to triage") as HTMLButtonElement).disabled).toBe(true);
  const box = screen.getByLabelText("What should change?") as HTMLTextAreaElement;
  fireEvent.keyDown(box, { key: "Enter", metaKey: true });
  expect(call).not.toHaveBeenCalledWith("revise_queue_item", expect.anything());
  fireEvent.change(box, { target: { value: "  Use the other file  " } });
  // A note the back end refuses stays in the box.
  fireEvent.keyDown(box, { key: "Enter", metaKey: true });
  expect(call).toHaveBeenLastCalledWith("revise_queue_item", { id: 34, note: "Use the other file" });
  await act(async () => done(false));
  expect(box.value).toBe("  Use the other file  ");
  fireEvent.click(btn("Send to triage"));
  expect(call).toHaveBeenLastCalledWith("revise_queue_item", { id: 34, note: "Use the other file" });
  expect((btn("Sending…") as HTMLButtonElement).disabled).toBe(true);
  expect((btn("Cancel") as HTMLButtonElement).disabled).toBe(true);
  await act(async () => done(true));
  expect(box.value).toBe("");
  fireEvent.click(btn("Cancel"));
  expect(call).toHaveBeenLastCalledWith("unhold_queue_item", { id: 34 });
});

test("while an agent runs the brief shows the full brief and no working strip", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "queue_history" ? [] : cmd === "queue_brief" ? "A brief" : undefined));
  const brief = (state: QueueItem["state"]) => (
    <BriefView item={item({ id: 32, state, step: "Reading", text: "Do the thing" })} error={null} personas={null} projects={[]} call={vi.fn(async () => true)} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { rerender } = render(brief("triaging"));
  await settle();
  expect(screen.queryByText("Agent is working")).toBeNull();
  expect(screen.getByRole("heading", { name: "Ticket" })).toBeTruthy();
  expect(screen.getByText("A brief")).toBeTruthy();
  rerender(brief("queued"));
  await settle();
  expect(screen.getByRole("button", { name: "Archive" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Delete" })).toBeTruthy();
  expect(screen.queryByText("Agent is working")).toBeNull();
});

test("a clarify item's brief shows neither the questions nor a button to talk: its conversation asks them", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "queue_history" ? [] : cmd === "queue_brief" ? "" : undefined));
  const questions = [{ question: "Which list?", header: "List", options: [{ label: "Archive", description: "" }, { label: "Queue", description: "" }], multiSelect: false }];
  const brief = (over: Partial<QueueItem>) => (
    <BriefView item={item({ id: 33, state: "clarify", ...over })} error={null} personas={null} projects={[]} call={vi.fn(async () => true)} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { rerender } = render(brief({ clarify: questions }));
  await settle();
  expect(screen.getByRole("heading", { name: "Questions for you" })).toBeTruthy();
  expect(screen.queryByText("Which list?")).toBeNull();
  expect(screen.getByText(/Starting the conversation…/)).toBeTruthy();
  expect(screen.queryByText(/Select the item in Clarify/)).toBeNull();
  expect(screen.queryByRole("button", { name: /Submit|Talk/ })).toBeNull();
  rerender(brief({ clarify: [], worker_report: "brief wrong\nWrong file." }));
  await settle();
  expect(screen.getByRole("heading", { name: "The ticket was wrong" })).toBeTruthy();
  expect(screen.getByText(/Starting the conversation…/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: /Talk/ })).toBeNull();
});

// --- a command running on an item or the project ---

const busyOn = (items: [number, string][], project = false) => ({ items: new Map(items), project });

test("a row with a command running says it is busy and disables its buttons and menus, not its links", () => {
  show({ items: [item({ id: 81, state: "work_failed" }), item({ id: 82, state: "proposed" }), item({ id: 83 }), item({ id: 84, state: "failed" })], busy: busyOn([[81, "retry_work"], [82, "x"], [83, "x"], [84, "x"]]) });
  expect(li(81).getAttribute("aria-busy")).toBe("true");
  expect([btn("Retry", li(81)).disabled, btn("Delete", li(81)).disabled]).toEqual([true, true]);
  expect([btn("Add", li(82)).disabled, btn("Discard", li(82)).disabled]).toEqual([true, true]);
  expect(within(li(83)).getAllByRole("combobox").map((s) => (s as HTMLSelectElement).disabled)).toEqual([true, true]);
  expect(btn("Ticket", li(83)).disabled).toBe(false);
  expect(btn("Retry", li(84)).disabled).toBe(true);
});

test("a row with no command running is not busy", () => {
  show({ items: [item({ id: 85, state: "stopped" })], busy: busyOn([[99, "x"]]) });
  expect(li(85).hasAttribute("aria-busy")).toBe(false);
  expect(btn("Retry", li(85)).disabled).toBe(false);
});

test("while a command runs on the project, Pause and the working limit are disabled", () => {
  const { rerender } = show({ limit: [2, 4], busy: busyOn([], true) });
  const limit = () => screen.getByRole("combobox", { name: /^Work in Progress Limit/ }) as HTMLSelectElement;
  expect(btn("Pause the queue").disabled).toBe(true);
  expect(limit().disabled).toBe(true);
  rerender({ busy: busyOn([]) });
  expect(btn("Pause the queue").disabled).toBe(false);
  expect(limit().disabled).toBe(false);
});

test("on the phone, Move to top and Move to bottom move an item, and are disabled while a command runs on it", () => {
  localStorage.setItem("queueArchive:proj", "1");
  const items = [item({ id: 86 }), item({ id: 87 })];
  const { p, rerender } = show({ items, phone: true });
  expect([btn("Move to top", li(86)).disabled, btn("Move to bottom", li(86)).disabled]).toEqual([true, false]);
  fireEvent.click(btn("Move to top", li(87)));
  expect(p.call).toHaveBeenLastCalledWith("move_queue_item", { id: 87, before: 86 });
  fireEvent.click(btn("Move to bottom", li(86)));
  expect(p.call).toHaveBeenLastCalledWith("move_queue_item", { id: 86, before: null });
  rerender({ busy: busyOn([[87, "x"]]) });
  expect([btn("Move to top", li(87)).disabled, btn("Move to bottom", li(87)).disabled]).toEqual([true, true]);
});

test("a drop into Overnight does not move the item when marking it overnight failed", async () => {
  const call = vi.fn(async (cmd: string) => cmd !== "set_queue_item_overnight");
  const { aside } = dragSetup({ call });
  under(section("overnight"));
  down(li(51));
  moveTo(aside, 10, 30);
  await act(async () => void up(aside));
  expect(call.mock.calls).toEqual([["set_queue_item_overnight", { id: 51, on: true }]]);
});

// The column as the app runs it: its items, call and busy state from useQueueState, over the mocked back end.
function Connected() {
  const q = useQueueState({ wasOpen: readOpen(), savedBrief: null, dialog: null, settingsOpen: false, pairOpen: false, archivedOpen: false, queueOpen: false, view: null, selectedId: "proj", contextId: "proj" });
  return <QueueColumn {...props()} items={q.queueHere} error={q.queueError ?? q.queueListError} paused={q.queuePaused} limit={q.queueLimit} full={q.queueFull} call={q.queueCall} busy={q.queueBusy} />;
}

// A back end with `items` in the queue whose command `cmd` waits until the test settles it.
function slowBackend(items: QueueItem[], cmd: string) {
  const done = { resolve: (_: unknown) => {}, reject: (_: unknown) => {} };
  let listed = items;
  vi.mocked(invoke).mockImplementation((async (c: string) => {
    if (c === cmd) return new Promise((resolve, reject) => Object.assign(done, { resolve, reject }));
    if (c === "list_queue") return listed;
    if (c === "list_all_queue") return [];
    if (c === "queue_ahead") return null;
    if (c === "queue_working_limit") return [1, 3];
    if (c === "queue_full_limits") return { agents: null, wip: [1, 1], trees: null };
    if (c === "queue_paused") return false;
    return quiet(c);
  }) as typeof invoke);
  return { done, list: (next: QueueItem[]) => (listed = next) };
}

test("the Next heading shows the pandas of the limits the queue's load says are full", async () => {
  slowBackend([item({ id: 95, project_id: "proj" })], "none");
  render(<Connected />);
  await settle();
  expect(pandas()).toEqual([["wip", "All 1 of this project's workers busy"]]);
});

test("Discard removes the row at once and the next load keeps it gone", async () => {
  const items = [item({ id: 91, project_id: "proj", state: "proposed" }), item({ id: 92, project_id: "proj" })];
  const back = slowBackend(items, "delete_queue_item");
  render(<Connected />);
  await settle();
  fireEvent.click(btn("Discard", li(91)));
  expect(li(91)).toBeNull();
  expect(li(92)).toBeTruthy();
  back.list([items[1]]);
  await act(async () => back.done.resolve(undefined));
  await settle();
  expect(li(91)).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a Discard the back end refuses brings the row back with the error", async () => {
  const back = slowBackend([item({ id: 93, project_id: "proj", state: "proposed" })], "delete_queue_item");
  render(<Connected />);
  await settle();
  fireEvent.click(btn("Discard", li(93)));
  expect(li(93)).toBeNull();
  await act(async () => back.done.reject("No such item"));
  expect(li(93)).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toBe("No such item");
});

test("a row's buttons are disabled while its command runs, and a second click sends nothing", async () => {
  const back = slowBackend([item({ id: 94, project_id: "proj", state: "work_failed" })], "retry_work");
  render(<Connected />);
  await settle();
  fireEvent.click(btn("Retry", li(94)));
  expect(li(94).getAttribute("aria-busy")).toBe("true");
  expect(btn("Retry", li(94)).disabled).toBe(true);
  expect(btn("Delete", li(94)).disabled).toBe(true);
  await act(async () => back.done.resolve(undefined));
  expect(li(94).hasAttribute("aria-busy")).toBe(false);
  expect(btn("Retry", li(94)).disabled).toBe(false);
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "retry_work")).toHaveLength(1);
});

test("Pause shows the queue paused at once and is disabled until the command ends", async () => {
  const back = slowBackend([], "set_queue_paused");
  render(<Connected />);
  await settle();
  fireEvent.click(btn("Pause the queue"));
  expect(btn("Resume the queue").disabled).toBe(true);
  expect(screen.getByText(/^Paused: /)).toBeTruthy();
  await act(async () => back.done.resolve(undefined));
  expect(btn(/the queue/).disabled).toBe(false);
});

test("a click on a list row outside its controls opens what the card opens; its controls do not", () => {
  const q = item({ state: "working" });
  const failed = item({ state: "failed" });
  const queued = item({ state: "queued" });
  const { p } = show({ items: [q, failed, queued] });
  fireEvent.click(li(q.id).querySelector(".queue-body")!);
  expect(p.onOpen).toHaveBeenLastCalledWith(q.id);
  expect(p.onOpen).toHaveBeenCalledTimes(1);
  fireEvent.click(li(q.id));
  expect(p.onOpen).toHaveBeenCalledTimes(2);
  fireEvent.click(btn("Ticket", li(q.id)));
  expect(p.onOpen).toHaveBeenLastCalledWith(q.id, true);
  expect(p.onOpen).toHaveBeenCalledTimes(3);
  fireEvent.click(btn("Retry", li(failed.id)));
  fireEvent.click(within(li(queued.id)).getByRole("combobox", { name: "Model" }));
  expect(p.onOpen).toHaveBeenCalledTimes(3);
});

// The sad pandas on the Next heading, each as its mark and hover text.
const pandas = () =>
  Array.from(section("next").querySelectorAll("h3 svg.sad-panda"), (s) => {
    expect(s.getAttribute("aria-label")).toBe(s.querySelector("title")!.textContent);
    return [s.getAttribute("data-mark"), s.getAttribute("aria-label")];
  });

test("the Next heading shows one sad panda for each full limit, with what is full as its hover text", () => {
  show({ items: [item({ waiting: "all 4 in use" })], full: { agents: [4, 4], wip: [2, 2], trees: [5, 4] } });
  expect(pandas()).toEqual([
    ["robot", "All 4 workers busy"],
    ["wip", "All 2 of this project's workers busy"],
    ["folder", "All 4 working trees in use"],
  ]);
  // Each draws its badge; the WIP one says so in letters.
  expect(section("next").querySelectorAll("h3 .panda-mark")).toHaveLength(3);
  expect(section("next").querySelector('[data-mark="wip"] text')!.textContent).toBe("WIP");
  // Only Next's heading, never Overnight's or a row.
  expect(section("overnight").querySelector(".sad-panda")).toBeNull();
  expect(document.querySelectorAll(".sad-panda")).toHaveLength(3);
});

test("the Next heading shows only the full limits' pandas, and none while every limit has room", () => {
  const { rerender } = show({ full: { agents: null, wip: null, trees: [4, 4] } });
  expect(pandas()).toEqual([["folder", "All 4 working trees in use"]]);
  rerender({ full: { agents: null, wip: null, trees: null } });
  expect(pandas()).toEqual([]);
  expect(section("next").querySelector(".queue-pandas")).toBeNull();
  rerender({ full: null });
  expect(pandas()).toEqual([]);
});

test("the pandas stay on Next's heading while Archive is open", () => {
  show({ full: { agents: [3, 3], wip: null, trees: null } });
  fireEvent.click(btn("Archive"));
  expect(btn("Next")).toBeTruthy();
  expect(pandas()).toEqual([["robot", "All 3 workers busy"]]);
});
