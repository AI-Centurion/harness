import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { ON_THIS_MAC } from "../mock/timers";
import { toggleCollapsed } from "../util";
import { TimersGroup } from "./TimersGroup";
import { type Timer, timersChanged } from "./timers";

let n = 0;
let project = "";
const timer = (id: number, prompt: string, over: Partial<Timer> = {}): Timer => ({ ...ON_THIS_MAC, id, project, cron: "0 * * * *", prompt, paused: false, created: "", last_fired: null, next_fire: null, unread: 0, ...over });

beforeEach(() => {
  n++;
  project = `timers${n}`;
  localStorage.clear();
  vi.mocked(invoke).mockClear();
});

const settle = () => act(async () => {});

test("lists this project's timers, marks the open one, and + opens the new-timer form", async () => {
  let all = [timer(1, "Check logs"), timer(2, "Nightly\nslow queries", { paused: true }), { ...timer(3, "Other"), project: "elsewhere" }];
  vi.mocked(invoke).mockImplementation((async () => all) as typeof invoke);
  const onView = vi.fn();
  render(<TimersGroup project={project} open rowKey="row" view={{ session: "row", timer: 1 }} onView={onView} />);
  await settle();
  expect(screen.getByRole("button", { name: "Check logs" }).getAttribute("aria-current")).toBe("true");
  expect(screen.queryByRole("button", { name: "Other" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Nightly (paused)" }));
  expect(onView).toHaveBeenCalledWith({ session: "row", timer: 2, label: "Nightly (paused)" });
  fireEvent.click(screen.getByRole("button", { name: "Add a timer" }));
  expect(onView).toHaveBeenLastCalledWith({ session: "row", timer: "new", label: "New timer" });
  all = [...all, timer(4, "Added")];
  timersChanged();
  await settle();
  expect(screen.getByRole("button", { name: "Added" })).toBeTruthy();
});

test("shows the error when the timers cannot be read", async () => {
  vi.mocked(invoke).mockImplementation((async () => {
    throw "no database";
  }) as typeof invoke);
  render(<TimersGroup project={project} open rowKey="row" view={null} onView={vi.fn()} />);
  await settle();
  expect(screen.getByText("no database")).toBeTruthy();
});

test("a timer with unread runs has a red dot, and the heading, open or folded, counts such timers, not their runs", async () => {
  let all = [timer(1, "Check logs", { unread: 5 }), timer(2, "Quiet"), timer(3, "Slow queries", { unread: 1 })];
  vi.mocked(invoke).mockImplementation((async () => all) as typeof invoke);
  render(<TimersGroup project={project} open rowKey="row" view={null} onView={vi.fn()} />);
  await settle();
  const row = (name: string) => screen.getByText(name).closest("button")!;
  expect(row("Check logs").querySelector(".gutter > .dot")!.getAttribute("aria-label")).toBe("Unread runs");
  expect(row("Quiet").querySelector(".dot")).toBeNull();
  expect(screen.getByRole("img", { name: "2 timers with unread runs" }).textContent).toBe("2");
  all = all.map((t) => (t.id === 1 ? { ...t, unread: 0 } : t));
  timersChanged();
  await settle();
  expect(row("Check logs").querySelector(".dot")).toBeNull();
  expect(screen.getByRole("img", { name: "1 timer with unread runs" }).textContent).toBe("1");
  await act(() => toggleCollapsed(`${project}/Timers`));
  const shut = screen.getByRole("button", { expanded: false });
  expect([shut.getAttribute("aria-label"), shut.querySelector(".waiting")!.textContent]).toEqual(["Timers, 3 hidden, 1 timer with unread runs", "1"]);
});

test("a timer on GitHub says under its row what its last change waits for", async () => {
  const all = [
    timer(1, "Running", { repository: "o/r" }),
    timer(2, "Waiting", { repository: "o/r", pull_request: "https://github.com/o/r/pull/1" }),
    timer(3, "Deleted", { repository: "o/r", removed: true, pull_request: "https://github.com/o/r/pull/1" }),
    timer(4, "Offline", { repository: "o/r", unpublished_changes: 1, publish_error: "offline" }),
    timer(5, "Saved", { repository: "o/r", unpublished_changes: 1 }),
  ];
  vi.mocked(invoke).mockImplementation((async () => all) as typeof invoke);
  render(<TimersGroup project={project} open rowKey="row" view={null} onView={vi.fn()} />);
  await settle();
  const under = (name: string) => screen.getByRole("button", { name }).nextElementSibling?.textContent;
  expect(["Running", "Waiting", "Deleted", "Offline", "Saved"].map(under)).toEqual([undefined, "Change waits for merge", "Deletion waits for merge", "Change not on GitHub yet", "Change on its way to GitHub"]);
});

test("a timer on GitHub shows its runs and open findings, and a warning before anything else", async () => {
  const on = { repository: "o/r" };
  const all = [timer(1, "Finds", on), timer(2, "Off", { ...on, pull_request: "https://github.com/o/r/pull/1" }), timer(3, "Unread", on), timer(4, "Unmerged", on)];
  const result = { runs_this_week: 0, runs: [], findings: [], workflow_state: "active", error: null };
  const results = [
    { ...result, timer: 1, runs_this_week: 1, findings: [{}, {}] },
    { ...result, timer: 2, workflow_state: "disabled_manually" },
    { ...result, timer: 3, workflow_state: null, error: "HTTP 403" },
    { ...result, timer: 4, workflow_state: null },
  ];
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "github_timer_results" ? results : all)) as typeof invoke);
  render(<TimersGroup project={project} open rowKey="row" view={null} onView={vi.fn()} />);
  await settle();
  const under = (name: string) => screen.getByRole("button", { name }).nextElementSibling?.textContent;
  expect(["Finds", "Off", "Unread", "Unmerged"].map(under)).toEqual(["1 run, 2 open findings", "Switched off on GitHub", "Results could not be read", undefined]);
});

test("GitHub is not asked for results when every timer runs on this Mac", async () => {
  vi.mocked(invoke).mockImplementation((async () => [timer(1, "Check logs")]) as typeof invoke);
  render(<TimersGroup project={project} open rowKey="row" view={null} onView={vi.fn()} />);
  await settle();
  expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).not.toContain("github_timer_results");
});
