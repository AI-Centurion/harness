import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { toggleCollapsed } from "../util";
import { TimersGroup } from "./TimersGroup";
import { type Timer, timersChanged } from "./timers";

let n = 0;
let project = "";
const timer = (id: number, prompt: string, over: Partial<Timer> = {}): Timer => ({ id, project, cron: "0 * * * *", prompt, paused: false, created: "", last_fired: null, next_fire: null, unread: 0, ...over });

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

test("a timer with unread runs needing attention shows their red count, and the folded group a red dot", async () => {
  vi.mocked(invoke).mockImplementation((async () => [timer(1, "Check logs", { unread: 2 }), timer(2, "Quiet")]) as typeof invoke);
  render(<TimersGroup project={project} open rowKey="row" view={null} onView={vi.fn()} />);
  await settle();
  const badge = screen.getByRole("img", { name: "2 unread runs need attention" });
  expect([badge.className, badge.textContent]).toEqual(["waiting", "2"]);
  expect(screen.getByRole("button", { name: "Quiet" }).querySelector(".waiting")).toBeNull();
  await act(() => toggleCollapsed(`${project}/Timers`));
  const shut = screen.getByRole("button", { expanded: false });
  expect([shut.getAttribute("aria-label"), !!shut.querySelector(".dot")]).toEqual(["Timers, 2 hidden, something here is waiting for you", true]);
});
