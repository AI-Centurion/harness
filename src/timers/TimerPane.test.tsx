import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { TimerPane } from "./TimerPane";
import type { Timer, TimerFinding } from "./timers";

let timer: Timer;
let findings: TimerFinding[];
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

function backend(over: Record<string, (a: any) => unknown> = {}) {
  const all: Record<string, (a: any) => unknown> = {
    list_timers: () => [timer],
    timer_findings: () => findings,
    add_timer: (a) => ({ ...timer, ...a, id: 9 }),
    update_timer: (a) => ({ ...timer, ...a }),
    pause_timer: (a) => ({ ...timer, paused: a.paused, next_fire: null }),
    ...over,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string, a: any) => all[cmd]?.(a)) as typeof invoke);
}

beforeEach(() => {
  timer = { id: 1, project: "p", cron: "0 * * * *", prompt: "Check logs\nand the database", paused: false, created: "2026-12-01T09:00:00Z", last_fired: null, next_fire: "2026-12-01T10:00:00Z" };
  findings = [{ id: 5, run: 2, text: "Disk full", created: "2026-12-01T10:00:00Z", run_started: "2026-12-01T10:00:00Z", queue_item: 40 }];
  vi.mocked(invoke).mockClear();
  backend();
});

const settle = () => act(async () => {});
const pane = (id: number | "new" = 1, onOpen = vi.fn(), onChat = vi.fn(async () => true), onRun = vi.fn()) => render(<TimerPane project="p" id={id} onChat={onChat} onRun={onRun} onOpen={onOpen} />);
const field = (name: string) => screen.getByRole("textbox", { name }) as HTMLInputElement;

test("shows the cron string in words, the prompt and the findings with their run", async () => {
  pane();
  await settle();
  expect(screen.getByRole("heading", { name: "Check logs" })).toBeTruthy();
  expect(screen.getByText("Every hour")).toBeTruthy();
  expect(screen.getByText(/and the database/)).toBeTruthy();
  expect(screen.getByText("Disk full")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Run 2" })).toBeTruthy();
});

test("a finding's run opens the conversation that found it", async () => {
  const onRun = vi.fn();
  pane(1, vi.fn(), vi.fn(async () => true), onRun);
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Run 2" }));
  expect(onRun).toHaveBeenCalledWith(40);
});

test("a finding's Chat starts a conversation about it, and Create ticket adds it to the queue once", async () => {
  const onChat = vi.fn(async () => true);
  pane(1, vi.fn(), onChat);
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Chat" }));
  expect(onChat).toHaveBeenCalledWith(expect.stringContaining("Disk full"));
  fireEvent.click(screen.getByRole("button", { name: "Create ticket" }));
  await settle();
  expect(calls("add_queue_item")).toEqual([{ project: "p", text: "Disk full", images: [] }]);
  expect(screen.getByText("Added to the queue.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Create ticket" })).toBeNull();
});

test("a ticket that could not be added shows why and can be tried again", async () => {
  backend({ add_queue_item: () => Promise.reject("queue is locked") });
  pane();
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Create ticket" }));
  await settle();
  expect(screen.getByText("queue is locked")).toBeTruthy();
  expect((screen.getByRole("button", { name: "Create ticket" }) as HTMLButtonElement).disabled).toBe(false);
});

test("Edit saves a new cron string and prompt; an unreadable cron string cannot be saved", async () => {
  pane();
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Edit" }));
  fireEvent.change(field("Cron string"), { target: { value: "every hour" } });
  expect(screen.getByText(/Write five fields/)).toBeTruthy();
  expect((screen.getByRole("button", { name: "Save" }) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.change(field("Cron string"), { target: { value: "*/5 * * * *" } });
  fireEvent.change(field("Prompt"), { target: { value: "Ping" } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await settle();
  expect(calls("update_timer")).toEqual([{ id: 1, cron: "*/5 * * * *", prompt: "Ping" }]);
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
  fireEvent.change(field("Prompt"), { target: { value: "bad" } });
  fireEvent.click(screen.getByRole("button", { name: "Add timer" }));
  await settle();
  expect(screen.getByText("The timer's prompt is empty.")).toBeTruthy();
  fireEvent.change(field("Prompt"), { target: { value: "Check logs" } });
  fireEvent.click(screen.getByRole("button", { name: "Add timer" }));
  await settle();
  expect(calls("add_timer").at(-1)).toEqual({ project: "p", cron: "0 * * * *", prompt: "Check logs" });
  expect(onOpen).toHaveBeenCalledWith(9);
});

test("says so when the timer is gone, or when its findings cannot be read", async () => {
  backend({ list_timers: () => [] });
  const { unmount } = pane();
  await settle();
  expect(screen.getByText("There is no timer 1.")).toBeTruthy();
  unmount();
  backend({ timer_findings: () => Promise.reject("findings are locked") });
  pane();
  await settle();
  expect(screen.getByText("findings are locked")).toBeTruthy();
});
