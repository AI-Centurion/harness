import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { ON_THIS_MAC } from "../mock/timers";
import { TimerPane } from "./TimerPane";
import type { Timer, TimerRun } from "./timers";

let timer: Timer;
let runs: TimerRun[];
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

function backend(over: Record<string, (a: any) => unknown> = {}) {
  const all: Record<string, (a: any) => unknown> = {
    list_timers: () => [timer],
    timer_runs: () => runs,
    add_timer: (a) => ({ ...timer, ...a, id: 9 }),
    update_timer: (a) => ({ ...timer, ...a }),
    pause_timer: (a) => ({ ...timer, paused: a.paused, next_fire: null }),
    ...over,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string, a: any) => all[cmd]?.(a)) as typeof invoke);
}

beforeEach(() => {
  timer = { ...ON_THIS_MAC, id: 1, project: "p", cron: "0 * * * *", prompt: "Check logs\n\n1. the API\n   - its `500s`", paused: false, created: "2026-12-01T09:00:00Z", last_fired: null, next_fire: "2026-12-01T10:00:00Z", unread: 1 };
  runs = [
    { id: 2, started: "2026-12-01T10:00:00Z", queue_item: 40, answer: "NEEDS ATTENTION: disk is full\n\n- api-1", findings: [{ id: 5, run: 2, text: "Disk full", created: "2026-12-01T10:00:00Z", ticket: null }], seen: false },
    { id: 1, started: "2026-12-01T09:00:00Z", queue_item: null, answer: "no issues", findings: [], seen: false },
  ];
  vi.mocked(invoke).mockClear();
  backend();
});

const settle = () => act(async () => {});
const pane = (id: number | "new" = 1, onOpen = vi.fn(), onChat = vi.fn(async () => true), onRun = vi.fn()) => render(<TimerPane project="p" id={id} onChat={onChat} onRun={onRun} onOpen={onOpen} />);
const field = (name: string) => screen.getByRole("textbox", { name }) as HTMLInputElement;

// The folded row of the run whose summary says `text`; the opened answer below may say it again.
const runRow = (text: string) => screen.getAllByText(text)[0].closest("details") as HTMLDetailsElement;

test("shows the cron string in words, and the prompt as Markdown under a closed Details", async () => {
  pane();
  await settle();
  expect(screen.getByRole("heading", { name: "Check logs" })).toBeTruthy();
  expect(screen.getByText("Every hour")).toBeTruthy();
  const details = screen.getByText("Details").closest("details") as HTMLDetailsElement;
  expect(details.open).toBe(false);
  expect(details.querySelector("ol li ul li code")?.textContent).toBe("500s");
});

test("lists every run folded to its answer's first line, with a red dot on an unread one", async () => {
  pane();
  await settle();
  expect(runRow("disk is full").open).toBe(false);
  expect(runRow("disk is full").querySelector("summary .dot")).toBeTruthy();
  expect(runRow("no issues").querySelector(".dot")).toBeNull();
  expect(runRow("disk is full").querySelector("ul li")?.textContent).toBe("api-1");
  expect(screen.getByText("Disk full")).toBeTruthy();
});

const click = async (text: string) => {
  fireEvent.click(runRow(text).querySelector("summary")!);
  await settle();
};
const marks = (text: string) => [...runRow(text).querySelectorAll("summary [role=img]")].map((e) => e.getAttribute("aria-label"));
const markSeen = () => backend({ see_timer_run: ({ id }) => void (runs = runs.map((r) => (r.id === id ? { ...r, seen: true } : r))) });

test("clicking an unread run clears its dot only, and leaves its triangle; opening the timer or a quiet run clears none", async () => {
  runs = [{ ...runs[0], id: 3, answer: "one finding", findings: [{ ...runs[0].findings[0], id: 6, run: 3 }] }, ...runs];
  markSeen();
  pane();
  await settle();
  await click("no issues");
  expect(calls("see_timer_run")).toEqual([]);
  expect([marks("one finding"), marks("disk is full"), marks("no issues")]).toEqual([["Unread"], ["Unread", "Important error"], []]);
  await click("disk is full");
  expect(calls("see_timer_run")).toEqual([{ id: 2 }]);
  expect([marks("one finding"), marks("disk is full")]).toEqual([["Unread"], ["Important error"]]);
  await click("disk is full");
  expect(calls("see_timer_run")).toEqual([{ id: 2 }]);
});

test("a run opened before its findings arrive becomes unread, and clears when clicked again", async () => {
  vi.useFakeTimers();
  try {
    runs = [{ ...runs[1], id: 3, answer: null }];
    markSeen();
    pane();
    await settle();
    await click("No answer yet.");
    expect(calls("see_timer_run")).toEqual([]);
    runs = [{ ...runs[0], findings: [{ id: 6, run: 3, text: "Slow", created: "", ticket: null }] }];
    await act(() => vi.advanceTimersByTimeAsync(15000));
    expect(marks("No answer yet.")).toEqual(["Unread"]);
    await click("No answer yet.");
    expect(calls("see_timer_run")).toEqual([{ id: 3 }]);
    expect(marks("No answer yet.")).toEqual([]);
  } finally {
    vi.useRealTimers();
  }
});

test("a run's link opens its conversation; a run without one has no link", async () => {
  const onRun = vi.fn();
  pane(1, vi.fn(), vi.fn(async () => true), onRun);
  await settle();
  expect(screen.getAllByRole("button", { name: "Open conversation" })).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Open conversation" }));
  expect(onRun).toHaveBeenCalledWith(40);
});

test("a finding's Chat starts a conversation about it, and Create ticket makes it a ticket once", async () => {
  const onChat = vi.fn(async () => true);
  pane(1, vi.fn(), onChat);
  await settle();
  fireEvent.click(within(document.querySelector(".timer-findings")!).getByRole("button", { name: "Chat" }));
  expect(onChat).toHaveBeenCalledWith(expect.stringContaining("Disk full"));
  fireEvent.click(screen.getByRole("button", { name: "Create ticket" }));
  await settle();
  expect(calls("ticket_timer_finding")).toEqual([{ project: "p", id: 5 }]);
  expect(screen.getByText("Added to the queue.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Create ticket" })).toBeNull();
  expect(calls("timer_runs").length).toBeGreaterThan(1);
});

test("a ticket that could not be added shows why and can be tried again", async () => {
  backend({ ticket_timer_finding: () => Promise.reject("queue is locked") });
  pane();
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Create ticket" }));
  await settle();
  expect(screen.getByText("queue is locked")).toBeTruthy();
  expect((screen.getByRole("button", { name: "Create ticket" }) as HTMLButtonElement).disabled).toBe(false);
});

test("a run whose finding became a ticket has a red dot; a run still going has no answer yet", async () => {
  runs = [{ id: 3, started: "2026-12-01T11:00:00Z", queue_item: 41, answer: null, findings: [{ id: 6, run: 3, text: "Slow", created: "", ticket: 90 }], seen: false }];
  backend();
  pane();
  await settle();
  expect(runRow("No answer yet.").querySelector(".dot")).toBeTruthy();
  expect(screen.getByText("Added to the queue.")).toBeTruthy();
});

test("Edit saves a new cron string and prompt; an unreadable cron string cannot be saved", async () => {
  pane();
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Edit" }));
  expect(field("Cron string").getAttribute("spellcheck")).toBe("false");
  fireEvent.change(field("Cron string"), { target: { value: "every hour" } });
  expect(screen.getByText(/Write five fields/)).toBeTruthy();
  expect((screen.getByRole("button", { name: "Save" }) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.change(field("Cron string"), { target: { value: "*/5 * * * *" } });
  fireEvent.change(field("Prompt"), { target: { value: "Ping" } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await settle();
  expect(calls("update_timer")).toEqual([{ id: 1, cron: "*/5 * * * *", prompt: "Ping", repository: null, secrets: [] }]);
  expect(screen.getByRole("heading", { name: "Ping" })).toBeTruthy();
  expect(screen.getByText("Every 5 minutes")).toBeTruthy();
});

test("Pause pauses and Resume resumes; Delete asks once more, then leaves the pane", async () => {
  const onOpen = vi.fn();
  backend({ pause_timer: (a) => ({ ...timer, paused: a.paused }) });
  pane(1, onOpen);
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Pause" }));
  await settle();
  expect(screen.getByRole("heading", { name: "Check logs (paused)" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Resume" }));
  await settle();
  expect(calls("pause_timer")).toEqual([{ id: 1, paused: true }, { id: 1, paused: false }]);
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  fireEvent.click(screen.getByRole("button", { name: "Keep" }));
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  fireEvent.click(screen.getByRole("button", { name: "Delete timer" }));
  await settle();
  expect(calls("delete_timer")).toEqual([{ id: 1 }]);
  expect(onOpen).toHaveBeenCalledWith(null);
});

test("the new-timer form adds the timer to the project and opens it; a refused one shows why", async () => {
  const onOpen = vi.fn();
  backend({ add_timer: (a) => (a.prompt === "bad" ? Promise.reject("The timer's prompt is empty.") : { ...timer, ...a, id: 9 }) });
  pane("new", onOpen);
  expect(screen.getByLabelText("New timer").tabIndex).toBe(0);
  fireEvent.change(field("Prompt"), { target: { value: "bad" } });
  fireEvent.click(screen.getByRole("button", { name: "Add timer" }));
  await settle();
  expect(screen.getByText("The timer's prompt is empty.")).toBeTruthy();
  fireEvent.change(field("Prompt"), { target: { value: "Check logs" } });
  fireEvent.click(screen.getByRole("button", { name: "Add timer" }));
  await settle();
  expect(calls("add_timer").at(-1)).toEqual({ project: "p", cron: "0 * * * *", prompt: "Check logs", repository: null, secrets: [] });
  expect(onOpen).toHaveBeenCalledWith(9);
});

test("says so when the timer is gone, when it has no runs, or when its runs cannot be read", async () => {
  backend({ list_timers: () => [] });
  const { unmount } = pane();
  await settle();
  expect(screen.getByText("There is no timer 1.")).toBeTruthy();
  unmount();
  backend({ timer_runs: () => [] });
  const second = pane();
  await settle();
  expect(screen.getByText("No runs yet.")).toBeTruthy();
  second.unmount();
  backend({ timer_runs: () => Promise.reject("runs are locked") });
  pane();
  await settle();
  expect(screen.getByText("runs are locked")).toBeTruthy();
});

test("Cancel leaves the form without saving", async () => {
  pane();
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Edit" }));
  fireEvent.change(field("Prompt"), { target: { value: "Ping" } });
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("textbox", { name: "Prompt" })).toBeNull();
  expect(screen.getByRole("heading", { name: "Check logs" })).toBeTruthy();
  expect(calls("update_timer")).toEqual([]);
});

test("says why the timer could not be read, paused or deleted", async () => {
  backend({ list_timers: () => Promise.reject("database is locked") });
  const { unmount } = pane();
  await settle();
  expect(screen.getByText("database is locked")).toBeTruthy();
  unmount();
  backend({ pause_timer: () => Promise.reject("cannot pause"), delete_timer: () => Promise.reject("cannot delete") });
  pane();
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Pause" }));
  await settle();
  expect(screen.getByText("cannot pause")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  fireEvent.click(screen.getByRole("button", { name: "Delete timer" }));
  await settle();
  expect(screen.getByText("cannot delete")).toBeTruthy();
});
