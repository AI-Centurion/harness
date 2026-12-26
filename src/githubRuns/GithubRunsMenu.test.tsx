import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { backend, calls, fail, settle } from "../log/log.helpers";
import { LogView } from "../log";
import { GithubRunsMenu } from "./GithubRunsMenu";
import { duration } from "./RunState";
import { type GithubRun, type JobStep, type RunJob } from "./types";

const NOW = Date.parse("2026-12-22T05:02:35Z");
const run = (over: Partial<GithubRun> = {}): GithubRun => ({ run_id: 7, command: "cargo test", url: "https://github.com/a/b/actions/runs/7", started_at: "2026-12-22T05:00:00Z", conclusion: null, finished_at: null, ...over });
const step = (number: number, name: string, over: Partial<JobStep> = {}): JobStep => ({ number, name, status: "completed", conclusion: "success", started_at: "2026-12-22T05:00:00Z", completed_at: "2026-12-22T05:00:04Z", ...over });
const job = (steps: JobStep[], over: Partial<RunJob> = {}): RunJob => ({ id: 5, name: "rust", status: "in_progress", conclusion: null, steps, ...over });
const RUNNING = step(2, "Run the command", { status: "in_progress", conclusion: null, completed_at: null });

beforeEach(() => void vi.useFakeTimers({ now: NOW }));
afterEach(() => void vi.useRealTimers());

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

async function openMenu() {
  render(<GithubRunsMenu itemId={3} />);
  await settle();
  fireEvent.click(screen.getByRole("button", { name: /on GitHub/ }));
  return screen.getByRole("dialog", { name: "Runs on GitHub" });
}

// Opens the menu and its run of `cargo test`.
async function openRun() {
  const menu = await openMenu();
  fireEvent.click(within(menu).getByRole("button", { name: /^(running|passed|failed) ?cargo test/ }));
  await settle();
  return within(menu);
}

test("the button shows only while the item has runs, and says how many go on", async () => {
  let runs: GithubRun[] = [];
  backend({ item_github_runs: () => runs });
  render(<GithubRunsMenu itemId={3} />);
  await settle();
  expect(screen.queryByRole("button")).toBeNull();
  runs = [run(), run({ run_id: 8, conclusion: "success", finished_at: "2026-12-22T05:01:00Z" })];
  await pass(3000);
  expect(screen.getByRole("button").textContent).toContain("1 running on GitHub");
  expect(screen.getByLabelText("running")).toBeTruthy();
  runs = [run({ conclusion: "timed_out", finished_at: "2026-12-22T05:01:00Z" }), runs[1]];
  await pass(3000);
  expect(screen.getByRole("button").textContent).toContain("2 runs finished on GitHub");
  expect(screen.getByLabelText("timed out")).toBeTruthy();
  expect(calls("item_github_runs")[0]).toEqual({ itemId: 3 });
});

test("a run's time counts up while it goes on, and its link opens it on GitHub", async () => {
  backend({ item_github_runs: () => [run()] });
  const menu = await openMenu();
  expect(menu.textContent).toContain("2m 35s");
  await pass(1000);
  expect(menu.textContent).toContain("2m 36s");
  fireEvent.click(within(menu).getByRole("button", { name: "Open cargo test on GitHub" }));
  expect(calls("open_url")).toEqual([{ url: run().url }]);
});

test("an open run's steps update until its jobs end, without the skipped and waiting ones", async () => {
  let jobs = [job([])];
  backend({ item_github_runs: () => [run()], github_run_jobs: () => jobs });
  const menu = await openRun();
  expect(menu.getByText("Waiting for a runner…")).toBeTruthy();
  jobs = [job([step(1, "Set up job"), RUNNING, step(3, "Upload", { conclusion: "skipped" }), step(4, "Clean up", { status: "queued", conclusion: null, started_at: null, completed_at: null })])];
  await pass(5000);
  expect(menu.getByRole("button", { name: /^(?!Open).*Set up job/ }).textContent).toContain("4s");
  expect(menu.queryByText("Upload")).toBeNull();
  expect(menu.queryByText("Clean up")).toBeNull();
  fireEvent.click(menu.getByRole("button", { name: /^(?!Open).*Run the command/ }));
  expect(menu.getByText(/when the step ends/)).toBeTruthy();
  expect(calls("github_step_log")).toEqual([]);
  jobs = [job([step(1, "Set up job")], { status: "completed", conclusion: "success" }), job([], { id: 6, name: "ui", status: "completed", conclusion: "skipped" })];
  await pass(5000);
  expect(menu.getByRole("heading", { name: "ui" })).toBeTruthy();
  const reads = calls("github_run_jobs").length;
  await pass(20000);
  expect(calls("github_run_jobs")).toHaveLength(reads);
});

test("each step has a link to its log on GitHub, while it runs and after it ends", async () => {
  backend({ item_github_runs: () => [run()], github_run_jobs: () => [job([step(1, "Set up job"), RUNNING])] });
  const menu = await openRun();
  fireEvent.click(menu.getByRole("button", { name: "Open Run the command's log on GitHub" }));
  fireEvent.click(menu.getByRole("button", { name: "Open Set up job's log on GitHub" }));
  expect(calls("open_url")).toEqual([{ url: `${run().url}/job/5#step:2:1` }, { url: `${run().url}/job/5#step:1:1` }]);
  expect(menu.getByRole("button", { name: /^(?!Open).*Run the command/ }).getAttribute("aria-expanded")).toBe("false");
});

test("a failed step's log is open from the start, asked for until GitHub has it, and a click shuts it", async () => {
  let log: string | null = null;
  backend({ item_github_runs: () => [run()], github_run_jobs: () => [job([step(2, "Run the command", { conclusion: "failure" })])], github_step_log: () => log });
  const menu = await openRun();
  expect(menu.getByText("Loading the log…")).toBeTruthy();
  log = "test b ... FAILED";
  await pass(5000);
  expect(menu.getByLabelText("Step log").textContent).toBe(log);
  expect(calls("github_step_log")).toEqual(Array(2).fill({ itemId: 3, runId: 7, jobId: 5, step: 2 }));
  await pass(20000);
  expect(calls("github_step_log")).toHaveLength(2);
  fireEvent.click(menu.getByRole("button", { name: /^(?!Open).*Run the command/ }));
  expect(menu.queryByLabelText("Step log")).toBeNull();
});

test("a log or steps that cannot be read say why, and an empty log says so", async () => {
  backend({ item_github_runs: () => [run()], github_run_jobs: fail("offline") });
  const menu = await openRun();
  expect(menu.getByText("offline")).toBeTruthy();
  backend({ item_github_runs: () => [run()], github_run_jobs: () => [job([step(1, "Set up job")])], github_step_log: fail("no access") });
  await pass(5000);
  fireEvent.click(menu.getByRole("button", { name: /^(?!Open).*Set up job/ }));
  await settle();
  expect(menu.getByText("no access")).toBeTruthy();
  backend({ item_github_runs: () => [run()], github_run_jobs: () => [job([step(1, "Set up job")])], github_step_log: () => "" });
  await pass(5000);
  expect(menu.getByText("This step wrote nothing.")).toBeTruthy();
});

test("Escape in the menu closes it and does not stop the agent; a press outside closes it too", async () => {
  backend({ item_github_runs: () => [run()] });
  render(<LogView sessionId="s1" transcript="s1" itemId={3} agent={{ name: "Fix it", working: true, pane: "%7" }} />);
  await settle();
  const button = screen.getByRole("button", { name: /on GitHub/ });
  fireEvent.click(button);
  expect(document.activeElement).toBe(screen.getByRole("dialog"));
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement).toBe(button);
  expect(calls("interrupt_pane")).toEqual([]);
  fireEvent.click(button);
  fireEvent.pointerDown(document.body);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a duration under a minute has seconds only", () => {
  expect([duration(-5), duration(59_400), duration(155_000)]).toEqual(["0s", "59s", "2m 35s"]);
});
