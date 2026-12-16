// A project's row in the sidebar: its name and counts, its actions menu, and the session rows under it.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ProjectRow } from "./project";
import { phoneLayout, prCache, type Project, type Row, type Session, type View } from "./util";

type Handler = (args: any) => unknown;

function backend(handlers: Record<string, Handler> = {}) {
  const all: Record<string, Handler> = {
    git_repo: () => ({ worktrees: [], branches: [] }),
    pull_requests: () => [],
    markdown_files: () => [],
    commented_pull_requests: () => [],
    pr_verdicts: () => [],
    clean_up_merged: () => null,
    ...handlers,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => all[cmd]?.(args)) as typeof invoke);
}

let n = 0;
let id = "";

beforeEach(() => {
  n++;
  id = `row${n}`;
  prCache.clear();
  localStorage.clear();
  backend();
});

afterEach(() => {
  vi.restoreAllMocks();
  phone(false);
});

// phoneLayout is the app's own MediaQueryList, read at each click; its `matches` is a getter, so it is shadowed.
const phone = (on: boolean) => Object.defineProperty(phoneLayout, "matches", { value: on, configurable: true });

const project = (over: Partial<Project> = {}): Project => ({
  id,
  name: "Proj",
  archived: false,
  created_at: "",
  updated_at: "",
  session_ids: [],
  project_contexts: [],
  files: [],
  cloud_sessions: [],
  account: null,
  account_kind: "claude",
  automatic: false,
  paused: false,
  below_line: false,
  production: false,
  dependabot_prs: false,
  dependabot_overrides: {},
  usage: null,
  queue: 0,
  ...over,
});

const session = (over: Partial<Session> = {}): Session => ({
  pid: 1,
  bridgeSessionId: null,
  name: "Talk",
  cwd: `/t${n}/r`,
  working: false,
  asking: false,
  sessionId: null,
  tmuxSession: null,
  tmuxPane: null,
  fable: false,
  previews: [],
  ...over,
});

type Props = Parameters<typeof ProjectRow>[0];

function row(over: Partial<Props> = {}) {
  const cb = {
    onSelect: vi.fn(),
    onRename: vi.fn(async (): Promise<string | null> => null),
    onArchive: vi.fn(async (): Promise<string | null> => null),
    onDelete: vi.fn(),
    onAddContexts: vi.fn(),
    onRemoveProjectContext: vi.fn(async (): Promise<string | null> => null),
    onAddFile: vi.fn(),
    onRemoveFile: vi.fn(async (): Promise<string | null> => null),
    onSettings: vi.fn(),
    onMetrics: vi.fn(),
    onToggleAutomatic: vi.fn(),
    onView: vi.fn(),
    onPrs: vi.fn(),
    prHere: () => true,
  };
  const props = (o: Partial<Props>): Props => ({
    project: project(),
    selected: false,
    rows: [],
    waiting: { questions: 0, prs: 0, blocked: false },
    unread: new Set(),
    worktreePrsOnly: false,
    sessionsFetches: 0,
    sessionsBusy: false,
    busy: false,
    productionQuality: false,
    accountTag: null,
    view: null,
    ...cb,
    ...o,
  });
  // The events that bubble out of the row, as React hands them to the sidebar.
  const outside = { onClick: vi.fn(), onKeyDown: vi.fn(), onMouseDown: vi.fn(), onContextMenu: vi.fn() };
  const el = (o: Partial<Props>) => (
    <ul className="sidebar" {...outside}>
      <ProjectRow {...props(o)} />
    </ul>
  );
  const r = render(el(over));
  return { ...cb, ...r, outside, rerender: (o: Partial<Props>) => r.rerender(el({ ...over, ...o })) };
}

const nameButton = () => document.querySelector<HTMLButtonElement>("button.name")!;
const trigger = () => screen.getByRole("button", { name: "Actions for Proj" });
const menu = () => screen.queryByRole("menu");
const item = (name: string) => screen.getByRole("menuitem", { name });
const settle = () => act(async () => {});
const ariaLabels = (el: Element) => [...el.querySelectorAll("[aria-label]")].map((e) => e.getAttribute("aria-label"));

test("the name shows no counts or marks when nothing waits", () => {
  row();
  expect(nameButton().textContent).toBe("Proj");
  expect(ariaLabels(nameButton())).toEqual([]);
  expect(nameButton().getAttribute("aria-current")).toBeNull();
  expect(nameButton().getAttribute("aria-expanded")).toBeNull();
  expect(nameButton().getAttribute("aria-describedby")).toBeNull();
  expect(document.querySelector("li.row")!.className).toBe("row");
  expect(document.querySelector("li.row")!.getAttribute("data-id")).toBe(id);
  expect(document.querySelector(".usage-bars")).toBeNull();
  expect(document.querySelector(".slide")).toBeNull();
  expect(document.querySelector("p")).toBeNull();
});

test("the name carries the waiting, unread and queue counts, the production mark and the account tag", () => {
  row({
    waiting: { questions: 2, prs: 1, blocked: false },
    unread: new Set(["a", "b"]),
    project: project({ queue: 3 }),
    productionQuality: true,
    accountTag: ["W", "will@example.com"],
  });
  const waiting = nameButton().querySelector(".waiting:not(.unread)")!;
  expect(waiting.textContent).toBe("3");
  expect(waiting.getAttribute("aria-label")).toBe("3 things waiting for you: 2 questions, 1 pull request ready to merge");
  expect(waiting.getAttribute("title")).toBe(waiting.getAttribute("aria-label"));
  const unread = nameButton().querySelector(".waiting.unread")!;
  expect(unread.textContent).toBe("2");
  expect(unread.getAttribute("aria-label")).toBe("2 things you have not opened");
  expect(unread.getAttribute("title")).toBe("2 things you have not opened");
  const queue = nameButton().querySelector(".queue-count")!;
  expect(queue.textContent).toBe("3");
  expect(queue.getAttribute("aria-label")).toBe("3 items are in the queue");
  expect(queue.getAttribute("title")).toBe("3 items are in the queue");
  expect(nameButton().querySelector(".fable")!.getAttribute("aria-label")).toBe("Production quality");
  const tag = nameButton().querySelector(".account-tag")!;
  expect(tag.textContent).toBe("W");
  expect(tag.getAttribute("title")).toBe("will@example.com");
  expect(nameButton().textContent).toBe("Proj323💪W");
});

test("one waiting question, one queued item, and more than nine unread things", () => {
  row({ waiting: { questions: 1, prs: 0, blocked: false }, unread: new Set(["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]), project: project({ queue: 1 }) });
  expect(nameButton().querySelector(".waiting:not(.unread)")!.getAttribute("aria-label")).toBe("1 thing waiting for you: 1 question");
  const unread = nameButton().querySelector(".waiting.unread")!;
  expect(unread.textContent).toBe("9+");
  expect(unread.getAttribute("aria-label")).toBe("10 things you have not opened");
  expect(nameButton().querySelector(".queue-count")!.getAttribute("aria-label")).toBe("1 item is in the queue");
});

test("nine unread things show as 9", () => {
  row({ unread: new Set(["1", "2", "3", "4", "5", "6", "7", "8", "9"]) });
  expect(nameButton().querySelector(".waiting.unread")!.textContent).toBe("9");
});

test("pull requests alone make the waiting count", () => {
  row({ waiting: { questions: 0, prs: 2, blocked: false } });
  expect(nameButton().querySelector(".waiting")!.getAttribute("aria-label")).toBe("2 things waiting for you: 2 pull requests ready to merge");
});

test("a click on another project's name selects it", () => {
  const r = row();
  fireEvent.click(nameButton());
  expect(r.onSelect).toHaveBeenCalledTimes(1);
});

test("a click on the open project's name folds its list away and back; opening it again unfolds it", () => {
  const rows: Row[] = [{ key: "s", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: true, rows });
  const slide = () => document.querySelector(".slide")!;
  expect(nameButton().getAttribute("aria-current")).toBe("true");
  expect(nameButton().getAttribute("aria-expanded")).toBe("true");
  expect(slide().getAttribute("data-open")).toBe("true");
  fireEvent.click(nameButton());
  expect(r.onSelect).not.toHaveBeenCalled();
  expect(nameButton().getAttribute("aria-expanded")).toBe("false");
  expect(slide().getAttribute("data-open")).toBe("false");
  expect(slide().hasAttribute("inert")).toBe(true);
  fireEvent.click(nameButton());
  expect(nameButton().getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(nameButton());
  r.rerender({ selected: false });
  expect(nameButton().getAttribute("aria-expanded")).toBeNull();
  expect(slide().getAttribute("data-open")).toBe("false");
  r.rerender({ selected: true });
  expect(nameButton().getAttribute("aria-expanded")).toBe("true");
});

test("the open project with no rows says nothing about being expanded", () => {
  row({ selected: true });
  expect(nameButton().getAttribute("aria-expanded")).toBeNull();
});

test("a double click renames; Enter saves and the name comes back focused", async () => {
  const r = row();
  fireEvent.doubleClick(nameButton());
  const input = screen.getByRole("textbox", { name: "Project name" }) as HTMLInputElement;
  expect(input.id).toBe(`rename-${id}`);
  expect(input.value).toBe("Proj");
  fireEvent.change(input, { target: { value: "New" } });
  input.blur();
  document.body.focus();
  fireEvent.keyDown(input, { key: "Enter" });
  await settle();
  expect(r.onRename).toHaveBeenCalledWith("New");
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(document.activeElement).toBe(nameButton());
});

test("a rename the back end refuses keeps the field open with its error", async () => {
  const r = row();
  r.onRename.mockResolvedValue("Taken");
  fireEvent.keyDown(nameButton(), { key: "F2" });
  const input = screen.getByRole("textbox", { name: "Project name" });
  fireEvent.change(input, { target: { value: "New" } });
  fireEvent.keyDown(input, { key: "Enter" });
  await settle();
  expect(screen.getByRole("textbox", { name: "Project name" })).toBeTruthy();
  expect(screen.getByText("Taken")).toBeTruthy();
});

test("F2 on the name renames, its default prevented; Escape cancels; other keys do nothing", () => {
  const r = row();
  expect(fireEvent.keyDown(nameButton(), { key: "F3" })).toBe(true);
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(fireEvent.keyDown(nameButton(), { key: "F2" })).toBe(false);
  const input = screen.getByRole("textbox", { name: "Project name" });
  fireEvent.keyDown(input, { key: "Escape" });
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(r.onRename).not.toHaveBeenCalled();
  expect(nameButton().textContent).toBe("Proj");
});

test("the actions button opens the menu at the sidebar's right edge, level with the row, its first item focused", () => {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return (this.classList.contains("sidebar") ? { right: 240, top: 0 } : { right: 0, top: 100 }) as DOMRect;
  });
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(300);
  row();
  expect(trigger().getAttribute("aria-expanded")).toBe("false");
  expect(trigger().id).toBe(`actions-${id}`);
  expect(trigger().getAttribute("aria-haspopup")).toBe("menu");
  fireEvent.click(trigger());
  expect(trigger().getAttribute("aria-expanded")).toBe("true");
  expect(menu()!.getAttribute("aria-label")).toBe("Actions for Proj");
  expect(menu()!.style.left).toBe("240px");
  expect(menu()!.style.top).toBe("100px");
  expect(document.activeElement).toBe(item("Metrics…"));
  expect(screen.getAllByRole("menuitem").map((b) => b.textContent)).toEqual([
    "Metrics…",
    "Project settings…",
    "Archive",
    "Delete project…",
  ]);
  const toggle = screen.getByRole("menuitemcheckbox", { name: "Automatic account switching" });
  expect(toggle.getAttribute("aria-checked")).toBe("false");
  expect(toggle.getAttribute("title")).toBe("Move to the next Claude account when one reaches its switch threshold");
});

test("the menu stays inside the window: pulled up from the bottom, never above the top", () => {
  let top = 600;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return (this.classList.contains("sidebar") ? { right: 10, top: 0 } : { right: 0, top }) as DOMRect;
  });
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(300);
  row();
  fireEvent.click(trigger());
  expect(menu()!.style.top).toBe(`${window.innerHeight - 300}px`);
  fireEvent.keyDown(menu()!, { key: "Escape" });
  top = -50;
  fireEvent.click(trigger());
  expect(menu()!.style.top).toBe("0px");
});

test("a right click on the row opens the menu, its default prevented", () => {
  row();
  expect(fireEvent.contextMenu(document.querySelector("li.row")!)).toBe(false);
  expect(menu()).toBeTruthy();
});

test("the context menu key and Shift+F10 open the menu; F10 alone does not", () => {
  row();
  const li = document.querySelector("li.row")!;
  expect(fireEvent.keyDown(li, { key: "F10" })).toBe(true);
  expect(menu()).toBeNull();
  expect(fireEvent.keyDown(li, { key: "x", shiftKey: true })).toBe(true);
  expect(menu()).toBeNull();
  expect(fireEvent.keyDown(li, { key: "F10", shiftKey: true })).toBe(false);
  expect(menu()).toBeTruthy();
  fireEvent.keyDown(menu()!, { key: "Escape" });
  expect(fireEvent.keyDown(li, { key: "ContextMenu" })).toBe(false);
  expect(menu()).toBeTruthy();
});

test("scrolling the sidebar or resizing the window closes the menu, and then neither is listened to", () => {
  row();
  const sidebar = document.querySelector(".sidebar")!;
  const removeSidebar = vi.spyOn(sidebar, "removeEventListener");
  const removeWindow = vi.spyOn(window, "removeEventListener");
  fireEvent.click(trigger());
  fireEvent.scroll(sidebar);
  expect(menu()).toBeNull();
  expect(removeSidebar).toHaveBeenCalledWith("scroll", expect.any(Function), true);
  expect(removeWindow).toHaveBeenCalledWith("resize", expect.any(Function));
  fireEvent.click(trigger());
  fireEvent(window, new Event("resize"));
  expect(menu()).toBeNull();
});

test("arrow keys, Home and End move through the menu and wrap; Escape closes it and focuses the actions button", () => {
  row();
  fireEvent.click(trigger());
  const items = [...menu()!.querySelectorAll("button")];
  const key = (k: string) => fireEvent.keyDown(document.activeElement!, { key: k });
  expect(key("ArrowUp")).toBe(false);
  expect(document.activeElement).toBe(items[items.length - 1]);
  key("ArrowDown");
  expect(document.activeElement).toBe(items[0]);
  key("ArrowDown");
  expect(document.activeElement).toBe(items[1]);
  key("End");
  expect(document.activeElement).toBe(items[items.length - 1]);
  key("Home");
  expect(document.activeElement).toBe(items[0]);
  key("ArrowUp");
  key("ArrowUp");
  expect(document.activeElement).toBe(items[items.length - 2]);
  expect(key("Escape")).toBe(false);
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(trigger());
});

test("other keys in the menu pass through to the row", () => {
  const r = row();
  fireEvent.click(trigger());
  expect(fireEvent.keyDown(document.activeElement!, { key: "a" })).toBe(true);
  expect(r.outside.onKeyDown).toHaveBeenCalledTimes(1);
  fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(r.outside.onKeyDown).toHaveBeenCalledTimes(1);
  fireEvent.click(trigger());
  expect(menu()).toBeTruthy();
});

test("the menu has no item for adding a Remote Control or cloud session", () => {
  row();
  fireEvent.click(trigger());
  expect(menu()!.textContent).not.toContain("Add Claude cloud session");
  expect(menu()!.textContent).not.toContain("Add Remote Control session");
});

test("each menu item closes the menu and does its action", async () => {
  const r = row();
  const pick = (name: string) => {
    fireEvent.click(trigger());
    fireEvent.click(item(name));
    expect(menu()).toBeNull();
  };
  pick("Metrics…");
  expect(r.onMetrics).toHaveBeenCalledTimes(1);
  pick("Project settings…");
  expect(r.onSettings).toHaveBeenCalledTimes(1);
  pick("Delete project…");
  expect(r.onDelete).toHaveBeenCalledTimes(1);
  pick("Archive");
  await settle();
  expect(r.onArchive).toHaveBeenCalledTimes(1);
  expect(document.querySelector(".error")).toBeNull();
});

test("an action's error shows under the row and describes the name", async () => {
  const r = row();
  r.onArchive.mockResolvedValue("Could not archive");
  fireEvent.click(trigger());
  fireEvent.click(item("Archive"));
  await settle();
  const error = screen.getByText("Could not archive");
  expect(error.id).toBe(`row-${id}-error`);
  expect(error.className).toBe("error");
  expect(nameButton().getAttribute("aria-describedby")).toBe(`row-${id}-error`);
  r.onArchive.mockResolvedValue("Archive failed again");
  fireEvent.click(trigger());
  fireEvent.click(item("Archive"));
  await settle();
  expect(screen.getByText("Archive failed again").id).toBe(`row-${id}-error`);
  expect(screen.queryByText("Could not archive")).toBeNull();
});

test("automatic account switching toggles, keeps the menu open and keeps focus on itself", () => {
  const r = row({ project: project({ automatic: true }) });
  fireEvent.click(trigger());
  const toggle = screen.getByRole("menuitemcheckbox", { name: "Automatic account switching" });
  expect(toggle.getAttribute("aria-checked")).toBe("true");
  fireEvent.click(toggle);
  expect(r.onToggleAutomatic).toHaveBeenCalledTimes(1);
  expect(menu()).toBeTruthy();
  expect(document.activeElement).toBe(toggle);
});

test("a row with no command running is not busy, and its menu items are enabled", () => {
  row();
  expect(nameButton().closest("li")!.hasAttribute("aria-busy")).toBe(false);
  fireEvent.click(trigger());
  expect(menu()!.hasAttribute("aria-busy")).toBe(false);
  expect(screen.getAllByRole("menuitem").some((b) => b.hasAttribute("aria-disabled"))).toBe(false);
  expect(screen.getByRole("menuitemcheckbox").hasAttribute("aria-disabled")).toBe(false);
});

test("while a command runs on the project, the row is busy and its menu items do nothing, keeping the menu open and focus put", () => {
  const r = row({ busy: true });
  expect(nameButton().closest("li")!.getAttribute("aria-busy")).toBe("true");
  fireEvent.click(trigger());
  expect(menu()!.getAttribute("aria-busy")).toBe("true");
  expect(screen.getAllByRole("menuitem").every((b) => b.getAttribute("aria-disabled") === "true")).toBe(true);
  fireEvent.click(item("Project settings…"));
  expect(r.onSettings).not.toHaveBeenCalled();
  expect(menu()).toBeTruthy();
  const toggle = screen.getByRole("menuitemcheckbox", { name: "Automatic account switching" });
  expect(toggle.getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(toggle);
  expect(r.onToggleAutomatic).not.toHaveBeenCalled();
  expect(menu()).toBeTruthy();
  expect(document.activeElement).toBe(toggle);
  // The arrow keys still move through the items.
  fireEvent.keyDown(toggle, { key: "Home" });
  expect(document.activeElement).toBe(item("Metrics…"));
});

test("the backdrop swallows a press and closes the menu on a click or right click, focusing the actions button", () => {
  const r = row();
  fireEvent.click(trigger());
  const backdrop = () => document.querySelector(".menu-backdrop")!;
  const outer = Object.values(r.outside);
  outer.forEach((f) => f.mockClear());
  expect(fireEvent.mouseDown(backdrop())).toBe(false);
  expect(menu()).toBeTruthy();
  fireEvent.click(backdrop());
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(trigger());
  outer.forEach((f) => expect(f).not.toHaveBeenCalled());
  fireEvent.click(trigger());
  outer.forEach((f) => f.mockClear());
  expect(fireEvent.contextMenu(backdrop())).toBe(false);
  expect(menu()).toBeNull();
  expect(document.querySelector(".menu-backdrop")).toBeNull();
  expect(document.activeElement).toBe(trigger());
  outer.forEach((f) => expect(f).not.toHaveBeenCalled());
});

test("a press in the menu keeps focus; focus leaving the menu closes it, moving inside it does not", () => {
  row();
  fireEvent.click(trigger());
  expect(fireEvent.mouseDown(item("Metrics…"))).toBe(false);
  fireEvent.blur(item("Metrics…"), { relatedTarget: item("Project settings…") });
  expect(menu()).toBeTruthy();
  fireEvent.blur(item("Metrics…"), { relatedTarget: nameButton() });
  expect(menu()).toBeNull();
  fireEvent.click(trigger());
  fireEvent.blur(item("Metrics…"), { relatedTarget: null });
  expect(menu()).toBeNull();
});

test("usage bars show the project's share of each limit, capped at full", () => {
  row({ project: project({ usage: [0.5, 140] }) });
  const bars = document.querySelector(".usage-bars")!;
  const label = "Estimated use by this project: less than 1% of the Claude account's 5-hour limit and about 140% of its weekly limit";
  expect(bars.getAttribute("aria-label")).toBe(label);
  expect(bars.getAttribute("title")).toBe(label);
  expect([...bars.querySelectorAll("span")].map((s) => s.style.width)).toEqual(["0.5%", "100%"]);
});

test("a dragged row carries its drag class", () => {
  row({ dragClass: "dragging" });
  expect(document.querySelector("li.row")!.className).toBe("row dragging");
});

test("rows without a session are named for their folder or cloud session, and marked for why they do not run", () => {
  const rows: Row[] = [
    { key: "o", old: { path: `/t${n}/old-repo`, tmux_session: null }, tmux: null, cwds: [] },
    { key: "c", cloud: { path: `/t${n}/cloudy`, tmux_session: null }, tmux: null, cwds: [] },
    { key: "c2", cloud: { path: "", tmux_session: null }, tmux: null, cwds: [] },
    { key: "u", tmux: "t", cwds: [] },
    { key: "u2", tmux: null, cwds: [] },
  ];
  row({ selected: true, rows });
  const lines = [...document.querySelectorAll(".row-line")];
  expect(lines.map((l) => l.querySelector(".who")!.textContent)).toEqual(["old-repo", "cloudy (cloud)", "Cloud session", "Untitled session", "Untitled session"]);
  expect(lines.map((l) => l.querySelector(".ring")!.getAttribute("aria-label"))).toEqual(["Not running", "Cloud session", "Cloud session", "Starting", "Not running"]);
  expect(lines.map((l) => l.getAttribute("title"))).toEqual([`/t${n}/old-repo`, `/t${n}/cloudy`, null, null, null]);
  expect(lines.map((l) => !!l.querySelector(".copy-address"))).toEqual([true, false, false, false, false]);
  expect(lines.map((l) => l.querySelector(".line")!.getAttribute("aria-expanded"))).toEqual([null, null, null, null, null]);
  expect(document.querySelectorAll(".dot").length).toBe(0);
});

test("a session's own name wins over its folder's", () => {
  const rows: Row[] = [
    { key: "o", old: { path: `/t${n}/old-repo`, tmux_session: null }, session: session({ name: "Mine" }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "c", cloud: { path: `/t${n}/cloudy`, tmux_session: null }, session: session({ name: null }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "o2", old: { path: `/t${n}/plain`, tmux_session: null }, session: session({ name: null }), tmux: null, cwds: [`/t${n}/r`] },
  ];
  row({ selected: true, rows });
  expect([...document.querySelectorAll(".row-line .who")].map((e) => e.textContent)).toEqual(["Mine", "cloudy (cloud)", "plain"]);
  expect(document.querySelectorAll(".row-line .ring").length).toBe(0);
});

test("a session row shows its state, its asking and unread dots, and whether it is the one shown", async () => {
  const rows: Row[] = [
    { key: "a", session: session({ working: true, fable: true, asking: true }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "b", session: session({ name: "Other" }), tmux: null, cwds: [`/t${n}/r`] },
  ];
  row({ selected: true, rows, view: { session: "a" }, unread: new Set(["s\nb"]) });
  await settle();
  const [a, b] = [...document.querySelectorAll(".row-line .line")];
  expect(ariaLabels(a)).toEqual(["Waiting for you", "Working", "Fable"]);
  expect(a.getAttribute("aria-current")).toBe("true");
  expect(a.getAttribute("aria-expanded")).toBe("true");
  expect(ariaLabels(b)).toEqual(["Unread", "Ready"]);
  expect(b.getAttribute("aria-current")).toBeNull();
  expect(b.getAttribute("aria-expanded")).toBe("false");
});

test("a session row shows a button for each preview it left running, which opens it without showing the row", async () => {
  const rows: Row[] = [
    { key: "a", session: session({ previews: ["http://127.0.0.1:8767"] }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "b", session: session({ name: "Other" }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "c", old: { path: `/t${n}/c`, tmux_session: null }, tmux: null, cwds: [] },
  ];
  const r = row({ selected: true, rows });
  await settle();
  const previews = [...document.querySelectorAll<HTMLButtonElement>(".row-line .preview")];
  expect(previews.map((b) => b.title)).toEqual(["Left running for you to look at: http://127.0.0.1:8767"]);
  fireEvent.click(screen.getByRole("button", { name: "Open http://127.0.0.1:8767" }));
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_url").map(([, a]) => a)).toEqual([{ url: "http://127.0.0.1:8767" }]);
  expect(r.onView).not.toHaveBeenCalled();
});

test("a session row is not the one shown while the view is on one of its pull requests, files or artifacts", async () => {
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: true, rows, view: { session: "a", pr: 1, cwd: `/t${n}/r` } });
  const line = () => document.querySelector(".row-line .line")!;
  expect(line().getAttribute("aria-current")).toBeNull();
  expect(line().getAttribute("aria-expanded")).toBe("true");
  r.rerender({ view: { session: "a", file: "/x.md" } });
  expect(line().getAttribute("aria-current")).toBeNull();
  r.rerender({ view: { session: "a", artifact: "x" } });
  expect(line().getAttribute("aria-current")).toBeNull();
  r.rerender({ view: { session: "a" }, selected: false });
  expect(line().getAttribute("aria-current")).toBe("true");
  expect(line().getAttribute("aria-expanded")).toBe("false");
  await settle();
});

test("clicking a session row shows it and focuses the message box", async () => {
  const raf = vi.spyOn(window, "requestAnimationFrame").mockImplementation((f) => (f(0), 0));
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: true, rows, view: null });
  const box = document.createElement("div");
  box.className = "log-send";
  box.appendChild(document.createElement("textarea"));
  document.body.appendChild(box);
  fireEvent.click(document.querySelector(".row-line .line")!);
  expect(r.onView).toHaveBeenCalledWith({ session: "a" });
  expect(raf).toHaveBeenCalled();
  expect(document.activeElement).toBe(box.querySelector("textarea"));
  box.remove();
  await settle();
});

test("clicking the shown, open session row hides its panel; the next view shows it again", async () => {
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const view: View = { session: "a" };
  const r = row({ selected: true, rows, view });
  const line = () => document.querySelector(".row-line .line")!;
  expect(line().getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(line());
  expect(r.onView).not.toHaveBeenCalled();
  expect(line().getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(line());
  expect(r.onView).toHaveBeenCalledWith({ session: "a" });
  r.rerender({ view: { session: "a" } });
  expect(line().getAttribute("aria-expanded")).toBe("true");
  await settle();
});

test("clicking the shown session row whose panel is not open shows it, and so does a shown row that is not selected", async () => {
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: false, rows, view: { session: "a" } });
  fireEvent.click(document.querySelector(".row-line .line")!);
  expect(r.onView).toHaveBeenCalledTimes(1);
  r.rerender({ selected: true, view: { session: "a", pr: 2, cwd: `/t${n}/r` } });
  fireEvent.click(document.querySelector(".row-line .line")!);
  expect(r.onView).toHaveBeenCalledTimes(2);
  await settle();
});

test("on the phone, a tap on the shown, open session row goes to its pane", async () => {
  phone(true);
  const raf = vi.spyOn(window, "requestAnimationFrame");
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: true, rows, view: { session: "a" } });
  fireEvent.click(document.querySelector(".row-line .line")!);
  expect(r.onView).toHaveBeenCalledWith({ session: "a" });
  expect(document.querySelector(".row-line .line")!.getAttribute("aria-expanded")).toBe("true");
  expect(raf).not.toHaveBeenCalled();
  await settle();
});

test("the project's own row puts its lists under the name, with no line of its own", async () => {
  const rows: Row[] = [{ key: "p", project: true, tmux: null, cwds: [`/t${n}/r`] }];
  row({ selected: true, rows });
  await settle();
  expect(document.querySelector(".row-line")).toBeNull();
  expect(document.querySelector(".sessions > li")).toBeTruthy();
  expect(document.querySelector(".sessions > li")!.textContent).not.toBe("");
});

test("a session row's pull requests follow the project's Dependabot switch for its folder", async () => {
  const cwd = `/t${n}/r`;
  const pr = (number: number, dependabot: boolean) => ({
    number,
    title: `Title ${number}`,
    headRefName: `b${number}`,
    baseRefName: "main",
    url: "",
    state: "OPEN",
    checks: { state: "none", failing: [] },
    involved: false,
    dependabot,
  });
  backend({ pull_requests: () => [pr(1, true), pr(2, false)] });
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [cwd] }];
  row({ selected: true, rows, view: { session: "a" }, worktreePrsOnly: true, project: project({ dependabot_overrides: { [cwd]: true } }) });
  await screen.findByText("#1 b1");
  expect(screen.queryByText("#2 b2")).toBeNull();
});

test("running workers show a robot head each and conversations a speech bubble each, just before the actions button", () => {
  row({ agents: { workers: 1, conversations: 2 } });
  const group = screen.getByRole("img", { name: "1 agent and 2 conversations running" });
  expect(group.textContent).toBe("");
  expect(group.querySelectorAll("svg.agent-icon")).toHaveLength(1);
  expect(group.querySelectorAll("svg.chat-icon")).toHaveLength(2);
  expect(group.getAttribute("title")).toBe("1 agent and 2 conversations running");
  expect(group.nextElementSibling).toBe(trigger());
});

test("running agents of one kind read without the other kind, in the singular or plural", () => {
  const r = row({ agents: { workers: 3, conversations: 0 } });
  expect(screen.getByRole("img", { name: "3 agents running" }).querySelectorAll("svg")).toHaveLength(3);
  r.rerender({ agents: { workers: 0, conversations: 1 } });
  expect(screen.getByRole("img", { name: "1 conversation running" }).querySelectorAll("svg.chat-icon")).toHaveLength(1);
});

test("no running agents or conversations show no icons", () => {
  const r = row();
  expect(document.querySelector(".agent-bubbles")).toBeNull();
  r.rerender({ agents: { workers: 0, conversations: 0 } });
  expect(document.querySelector(".agent-bubbles")).toBeNull();
});
